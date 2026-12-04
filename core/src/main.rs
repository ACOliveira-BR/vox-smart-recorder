use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use chrono::Local;
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;
use vox_core::{
    audio,
    config::AppConfig,
    db::{self, PromptTemplate, Recording},
    devices::{ble::BleAdapter, usb_storage::UsbStorageAdapter, DeviceAdapter, DeviceFile, DeviceInfo},
    export, prompts, providers, recorder, secrets, transcription,
};

struct AppState {
    cfg: AppConfig,
    db: Mutex<Connection>,
    last_activity: Mutex<Instant>,
    active_rec: Mutex<Option<recorder::ActiveRecording>>,
}

impl AppState {
    fn touch(&self) {
        if let Ok(mut t) = self.last_activity.lock() {
            *t = Instant::now();
        }
    }

    fn verify_auth(&self, headers: &HeaderMap) -> Result<(), StatusCode> {
        let expected = format!("Bearer {}", self.cfg.session_token);
        match headers.get("authorization").and_then(|v| v.to_str().ok()) {
            Some(val) if val == expected => Ok(()),
            _ => Err(StatusCode::UNAUTHORIZED),
        }
    }
}

#[derive(Deserialize)]
struct ImportReq {
    path: String,
    source: Option<String>,
}

#[derive(Deserialize)]
struct TranscribeReq {
    recording_id: String,
    model: Option<String>,
    language: Option<String>,
}

#[derive(Deserialize)]
struct ExportReq {
    recording_id: String,
    format: String,
    output_dir: Option<String>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

#[derive(Deserialize)]
struct ApplyPromptReq {
    recording_id: String,
    prompt_id: String,
    provider: String,
    participants: Option<String>,
}

#[derive(Deserialize)]
struct SaveKeyReq {
    provider: String,
    api_key: String,
}

#[derive(Deserialize)]
struct DeviceFilesQuery {
    device_id: String,
}

#[derive(Deserialize)]
struct TransferReq {
    device_id: String,
    file_path: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = AppConfig::init()?;
    let conn = db::init_db(&cfg.db_path)?;
    let port = cfg.port;
    let timeout = cfg.idle_timeout_secs;

    let state = Arc::new(AppState {
        cfg,
        db: Mutex::new(conn),
        last_activity: Mutex::new(Instant::now()),
        active_rec: Mutex::new(None),
    });

    let idle_state = Arc::clone(&state);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let elapsed = idle_state.last_activity.lock().unwrap().elapsed().as_secs();
            if elapsed >= timeout {
                std::process::exit(0);
            }
        }
    });

    let app = Router::new()
        .route("/health", get(health))
        .route("/recordings", get(list_recordings))
        .route("/recordings/import", post(import_recording))
        .route("/transcribe", post(transcribe_recording))
        .route("/prompts", get(list_prompts))
        .route("/prompts/apply", post(apply_prompt))
        .route("/export", post(export_recording))
        .route("/search", get(search_fts))
        .route("/record/start", post(start_record))
        .route("/record/stop", post(stop_record))
        .route("/settings/key", post(save_api_key))
        .route("/devices/scan", get(scan_devices))
        .route("/devices/files", get(list_device_files))
        .route("/devices/transfer", post(transfer_device_file))
        .with_state(state);

    let addr = format!("127.0.0.1:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    st.touch();
    Json(serde_json::json!({ "status": "ok", "version": "0.1.0" }))
}

async fn list_recordings(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<Recording>>, StatusCode> {
    st.verify_auth(&headers)?;
    st.touch();

    let conn = st.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, title, original_path, sha256, source, format, duration_secs, size_bytes, status, created_at FROM recordings ORDER BY created_at DESC")
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let rows = stmt
        .query_map([], |r| {
            Ok(Recording {
                id: r.get(0)?,
                title: r.get(1)?,
                original_path: r.get(2)?,
                sha256: r.get(3)?,
                source: r.get(4)?,
                format: r.get(5)?,
                duration_secs: r.get(6)?,
                size_bytes: r.get(7)?,
                status: r.get(8)?,
                created_at: r.get(9)?,
            })
        })
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .filter_map(Result::ok)
        .collect();

    Ok(Json(rows))
}

async fn import_recording(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ImportReq>,
) -> Result<Json<Recording>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let src_path = PathBuf::from(&req.path);
    let imported = audio::import_audio_file(&src_path, &st.cfg.audio_dir)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let id = Uuid::new_v4().to_string();
    let title = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Gravação")
        .to_string();
    let now = Local::now().to_rfc3339();
    let source = req.source.unwrap_or_else(|| "file".to_string());

    let conn = st.db.lock().unwrap();
    conn.execute(
        "INSERT INTO recordings (id, title, original_path, sha256, source, format, duration_secs, size_bytes, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'imported', ?9)",
        params![
            id,
            title,
            imported.stored_path.to_string_lossy().to_string(),
            imported.sha256,
            source,
            imported.format,
            imported.duration_secs,
            imported.size_bytes,
            now
        ],
    )
    .map_err(|e| (StatusCode::CONFLICT, format!("Arquivo já importado ou erro no banco: {}", e)))?;

    Ok(Json(Recording {
        id,
        title,
        original_path: imported.stored_path.to_string_lossy().to_string(),
        sha256: imported.sha256,
        source,
        format: imported.format,
        duration_secs: imported.duration_secs,
        size_bytes: imported.size_bytes,
        status: "imported".into(),
        created_at: now,
    }))
}

async fn transcribe_recording(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<TranscribeReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let (audio_path, title): (String, String) = {
        let conn = st.db.lock().unwrap();
        conn.query_row(
            "SELECT original_path, title FROM recordings WHERE id = ?1",
            params![req.recording_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| (StatusCode::NOT_FOUND, "Gravação não encontrada".into()))?
    };

    let model_name = req.model.unwrap_or_else(|| "small".to_string());
    let lang = req.language.unwrap_or_else(|| "pt".to_string());
    let model_path = st.cfg.models_dir.join(format!("ggml-{}.bin", model_name));
    let base_name = format!("{}_{}", Local::now().format("%Y-%m-%d_%H-%M"), title.replace(' ', "-"));

    let result = transcription::run_whisper_cpp(
        &PathBuf::from(&audio_path),
        &model_path,
        &lang,
        &st.cfg.transcriptions_dir,
        &base_name,
    )
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let tr_id = Uuid::new_v4().to_string();
    let now = Local::now().to_rfc3339();
    let conn = st.db.lock().unwrap();
    conn.execute(
        "INSERT INTO transcriptions (id, recording_id, engine, model, language, text_plain, json_path, md_path, created_at)
         VALUES (?1, ?2, 'whisper.cpp', ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            tr_id,
            req.recording_id,
            model_name,
            lang,
            result.text_plain,
            result.json_path.to_string_lossy().to_string(),
            result.md_path.to_string_lossy().to_string(),
            now
        ],
    )
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let _ = conn.execute(
        "UPDATE recordings SET status = 'transcribed' WHERE id = ?1",
        params![req.recording_id],
    );
    let _ = conn.execute(
        "INSERT INTO search_index (recording_id, title, transcription_text, document_text) VALUES (?1, ?2, ?3, '')",
        params![req.recording_id, title, result.text_plain],
    );

    Ok(Json(serde_json::json!({
        "transcription_id": tr_id,
        "text": result.text_plain,
        "md_path": result.md_path,
        "json_path": result.json_path
    })))
}

async fn list_prompts(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<PromptTemplate>>, StatusCode> {
    st.verify_auth(&headers)?;
    st.touch();

    let conn = st.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, name, description, body, is_default FROM prompts ORDER BY CAST(id AS INTEGER)")
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let rows = stmt
        .query_map([], |r| {
            Ok(PromptTemplate {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                body: r.get(3)?,
                is_default: r.get::<_, i32>(4)? == 1,
            })
        })
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .filter_map(Result::ok)
        .collect();

    Ok(Json(rows))
}

async fn apply_prompt(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ApplyPromptReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let (title, created_at, duration_secs, text_plain, lang, prompt_name, prompt_body): (
        String, String, f64, String, String, String, String,
    ) = {
        let conn = st.db.lock().unwrap();
        let (t, c, d, txt, l) = conn
            .query_row(
                "SELECT r.title, r.created_at, r.duration_secs, t.text_plain, t.language
                 FROM recordings r JOIN transcriptions t ON t.recording_id = r.id
                 WHERE r.id = ?1 ORDER BY t.created_at DESC LIMIT 1",
                params![req.recording_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(|_| (StatusCode::NOT_FOUND, "Transcrição não encontrada.".into()))?;

        let (pn, pb) = conn
            .query_row(
                "SELECT name, body FROM prompts WHERE id = ?1",
                params![req.prompt_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| (StatusCode::NOT_FOUND, "Prompt não encontrado.".into()))?;

        (t, c, d, txt, l, pn, pb)
    };

    let rendered = prompts::render_prompt(
        &prompt_body,
        &prompts::PromptContext {
            transcription: text_plain,
            filename: title.clone(),
            date: created_at,
            duration: format!("{:.0}s", duration_secs),
            language: lang,
            participants: req.participants.unwrap_or_else(|| "Não informado".into()),
        },
    );

    let generated = providers::run_llm_prompt(&req.provider, &rendered)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?;

    let doc_id = Uuid::new_v4().to_string();
    let doc_filename = format!(
        "{}_{}_{}.md",
        Local::now().format("%Y-%m-%d_%H-%M"),
        title.replace(' ', "-"),
        prompt_name.replace(' ', "-")
    );
    let doc_path = st.cfg.documents_dir.join(doc_filename);
    std::fs::write(&doc_path, &generated).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let conn = st.db.lock().unwrap();
    let _ = conn.execute(
        "INSERT INTO documents (id, recording_id, prompt_id, title, content, output_path, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            doc_id,
            req.recording_id,
            req.prompt_id,
            prompt_name,
            generated,
            doc_path.to_string_lossy().to_string(),
            Local::now().to_rfc3339()
        ],
    );

    Ok(Json(serde_json::json!({
        "document_id": doc_id,
        "content": generated,
        "output_path": doc_path
    })))
}

async fn export_recording(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ExportReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let (title, text): (String, String) = {
        let conn = st.db.lock().unwrap();
        conn.query_row(
            "SELECT r.title, t.text_plain FROM recordings r
             JOIN transcriptions t ON t.recording_id = r.id
             WHERE r.id = ?1 ORDER BY t.created_at DESC LIMIT 1",
            params![req.recording_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| (StatusCode::NOT_FOUND, "Transcrição não encontrada para esta gravação".into()))?
    };

    let out_dir = req
        .output_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| st.cfg.documents_dir.clone());
    let filename = format!(
        "{}_{}.{}",
        Local::now().format("%Y-%m-%d_%H-%M"),
        title.replace(' ', "-"),
        req.format.to_lowercase()
    );
    let dest = out_dir.join(filename);

    export::export_content(&req.format, &title, &text, &[], &dest)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    Ok(Json(serde_json::json!({ "exported_path": dest })))
}

async fn search_fts(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Vec<serde_json::Value>>, StatusCode> {
    st.verify_auth(&headers)?;
    st.touch();

    let conn = st.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT recording_id, title, snippet(search_index, 2, '[', ']', '...', 18)
             FROM search_index WHERE search_index MATCH ?1 LIMIT 30",
        )
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let results = stmt
        .query_map(params![q.q], |r| {
            Ok(serde_json::json!({
                "recording_id": r.get::<_, String>(0)?,
                "title": r.get::<_, String>(1)?,
                "snippet": r.get::<_, String>(2)?
            }))
        })
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .filter_map(Result::ok)
        .collect();

    Ok(Json(results))
}

async fn start_record(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let mut guard = st.active_rec.lock().unwrap();
    if guard.is_some() {
        return Err((StatusCode::CONFLICT, "Já existe uma gravação em andamento.".into()));
    }

    let rec = recorder::start_mic_recording(&st.cfg.audio_dir)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let path_str = rec.output_path.to_string_lossy().to_string();
    *guard = Some(rec);

    Ok(Json(serde_json::json!({ "status": "recording", "path": path_str })))
}

async fn stop_record(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let rec = st.active_rec.lock().unwrap().take()
        .ok_or((StatusCode::BAD_REQUEST, "Nenhuma gravação ativa.".into()))?;
    rec.stop_flag.store(true, std::sync::atomic::Ordering::Relaxed);
    tokio::time::sleep(Duration::from_millis(250)).await;

    Ok(Json(serde_json::json!({ "status": "stopped", "path": rec.output_path })))
}

async fn save_api_key(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<SaveKeyReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    secrets::set_api_key(&req.provider, &req.api_key)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::json!({ "saved": true, "provider": req.provider })))
}

async fn scan_devices(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<DeviceInfo>>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let mut all = Vec::new();
    if let Ok(usb) = UsbStorageAdapter.discover().await {
        all.extend(usb);
    }
    if let Ok(ble) = BleAdapter.discover().await {
        all.extend(ble);
    }

    Ok(Json(all))
}

async fn list_device_files(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<DeviceFilesQuery>,
) -> Result<Json<Vec<DeviceFile>>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let mut files = if q.device_id.starts_with("usb:") {
        UsbStorageAdapter
            .list_files(&q.device_id)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
    } else {
        BleAdapter
            .list_files(&q.device_id)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
    };

    let conn = st.db.lock().unwrap();
    for f in &mut files {
        if let Ok(hash) = audio::compute_sha256(Path::new(&f.path)) {
            let exists: i64 = conn
                .query_row("SELECT COUNT(1) FROM recordings WHERE sha256 = ?1", params![hash], |r| r.get(0))
                .unwrap_or(0);
            f.already_imported = exists > 0;
        }
    }

    Ok(Json(files))
}

async fn transfer_device_file(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<TransferReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    st.verify_auth(&headers).map_err(|c| (c, "Não autorizado".into()))?;
    st.touch();

    let imported = audio::import_audio_file(Path::new(&req.file_path), &st.cfg.audio_dir)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let id = Uuid::new_v4().to_string();
    let title = Path::new(&req.file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Gravador")
        .to_string();
    let now = Local::now().to_rfc3339();
    let source = if req.device_id.starts_with("usb:") { "usb" } else { "bluetooth" };

    let conn = st.db.lock().unwrap();
    conn.execute(
        "INSERT INTO recordings (id, title, original_path, sha256, source, format, duration_secs, size_bytes, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'imported', ?9)",
        params![
            id,
            title,
            imported.stored_path.to_string_lossy().to_string(),
            imported.sha256,
            source,
            imported.format,
            imported.duration_secs,
            imported.size_bytes,
            now
        ],
    )
    .map_err(|e| (StatusCode::CONFLICT, format!("Arquivo já importado: {}", e)))?;

    Ok(Json(serde_json::json!({
        "recording_id": id,
        "stored_path": imported.stored_path
    })))
}
