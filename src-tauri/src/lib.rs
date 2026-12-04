pub mod audio;
pub mod config;
pub mod db;
pub mod devices;
pub mod export;
pub mod prompts;
pub mod providers;
pub mod recorder;
pub mod secrets;
pub mod transcription;

use chrono::Local;
use config::AppConfig;
use db::{PromptTemplate, Recording};
use devices::{ble::BleAdapter, usb_storage::UsbStorageAdapter, DeviceAdapter, DeviceFile, DeviceInfo};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::State;
use uuid::Uuid;

struct AppState {
    cfg: AppConfig,
    db: Mutex<Connection>,
    active_rec: Mutex<Option<recorder::ActiveRecording>>,
}

#[tauri::command]
fn list_recordings(st: State<'_, AppState>) -> Result<Vec<Recording>, String> {
    let conn = st.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, title, original_path, sha256, source, format, duration_secs, size_bytes, status, created_at FROM recordings ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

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
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(rows)
}

#[tauri::command]
fn import_recording(st: State<'_, AppState>, path: String, source: Option<String>) -> Result<Recording, String> {
    let src_path = PathBuf::from(&path);
    let imported = audio::import_audio_file(&src_path, &st.cfg.audio_dir).map_err(|e| e.to_string())?;

    let id = Uuid::new_v4().to_string();
    let title = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Gravação")
        .to_string();
    let now = Local::now().to_rfc3339();
    let src_label = source.unwrap_or_else(|| "file".to_string());

    let conn = st.db.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO recordings (id, title, original_path, sha256, source, format, duration_secs, size_bytes, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'imported', ?9)",
        params![
            id,
            title,
            imported.stored_path.to_string_lossy().to_string(),
            imported.sha256,
            src_label,
            imported.format,
            imported.duration_secs,
            imported.size_bytes,
            now
        ],
    )
    .map_err(|e| format!("Arquivo já importado ou erro no banco: {}", e))?;

    Ok(Recording {
        id,
        title,
        original_path: imported.stored_path.to_string_lossy().to_string(),
        sha256: imported.sha256,
        source: src_label,
        format: imported.format,
        duration_secs: imported.duration_secs,
        size_bytes: imported.size_bytes,
        status: "imported".into(),
        created_at: now,
    })
}

#[tauri::command]
fn delete_recording(st: State<'_, AppState>, recording_id: String) -> Result<(), String> {
    let conn = st.db.lock().map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM recordings WHERE id = ?1", params![recording_id])
        .map_err(|e| e.to_string())?;
    let _ = conn.execute("DELETE FROM search_index WHERE recording_id = ?1", params![recording_id]);
    Ok(())
}

#[tauri::command]
fn get_latest_transcription(st: State<'_, AppState>, recording_id: String) -> Result<String, String> {
    let conn = st.db.lock().map_err(|e| e.to_string())?;
    conn.query_row(
        "SELECT text_plain FROM transcriptions WHERE recording_id = ?1 ORDER BY created_at DESC LIMIT 1",
        params![recording_id],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn transcribe_local(
    st: State<'_, AppState>,
    recording_id: String,
    model: Option<String>,
    language: Option<String>,
) -> Result<serde_json::Value, String> {
    let (audio_path, title): (String, String) = {
        let conn = st.db.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT original_path, title FROM recordings WHERE id = ?1",
            params![recording_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "Gravação não encontrada.".to_string())?
    };

    let model_name = model.unwrap_or_else(|| "small".to_string());
    let lang = language.unwrap_or_else(|| "pt".to_string());
    let model_path = st.cfg.models_dir.join(format!("ggml-{}.bin", model_name));
    let out_dir = st.cfg.transcriptions_dir.clone();
    let base_name = format!("{}_{}", Local::now().format("%Y-%m-%d_%H-%M"), title.replace(' ', "-"));
    let model_name = model.unwrap_or_else(|| "small".to_string());
    let lang = language.unwrap_or_else(|| "pt".to_string());
    let lang_for_db = lang.clone();
    let result = tokio::task::spawn_blocking(move || {
        transcription::run_whisper_cpp(&PathBuf::from(&audio_path), &model_path, &lang, &out_dir, &base_name)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    let tr_id = Uuid::new_v4().to_string();
    let now = Local::now().to_rfc3339();
    {
        let conn = st.db.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO transcriptions (id, recording_id, engine, model, language, text_plain, json_path, md_path, created_at)
             VALUES (?1, ?2, 'whisper.cpp', ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                tr_id,
                recording_id,
                model_name,
                language.unwrap_or_else(|| "pt".to_string()),
                result.text_plain,
                result.json_path.to_string_lossy().to_string(),
                result.md_path.to_string_lossy().to_string(),
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        let _ = conn.execute("UPDATE recordings SET status = 'transcribed' WHERE id = ?1", params![recording_id]);
        let _ = conn.execute(
            "INSERT INTO search_index (recording_id, title, transcription_text, document_text) VALUES (?1, ?2, ?3, '')",
            params![recording_id, title, result.text_plain],
        );
    }

    Ok(serde_json::json!({
        "transcription_id": tr_id,
        "text": result.text_plain,
        "md_path": result.md_path,
        "json_path": result.json_path
    }))
}

#[tauri::command]
fn list_prompts(st: State<'_, AppState>) -> Result<Vec<PromptTemplate>, String> {
    let conn = st.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, name, description, body, is_default FROM prompts ORDER BY CAST(id AS INTEGER)")
        .map_err(|e| e.to_string())?;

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
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(rows)
}

#[tauri::command]
fn create_prompt(st: State<'_, AppState>, name: String, description: String, body: String) -> Result<(), String> {
    let conn = st.db.lock().map_err(|e| e.to_string())?;
    let id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO prompts (id, name, description, body, is_default) VALUES (?1, ?2, ?3, ?4, 0)",
        params![id, name, description, body],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn apply_prompt(
    st: State<'_, AppState>,
    recording_id: String,
    prompt_id: String,
    provider: String,
    participants: Option<String>,
) -> Result<serde_json::Value, String> {
    let (title, created_at, duration_secs, text_plain, lang, prompt_name, prompt_body): (
        String, String, f64, String, String, String, String,
    ) = {
        let conn = st.db.lock().map_err(|e| e.to_string())?;
        let (t, c, d, txt, l) = conn
            .query_row(
                "SELECT r.title, r.created_at, r.duration_secs, t.text_plain, t.language
                 FROM recordings r JOIN transcriptions t ON t.recording_id = r.id
                 WHERE r.id = ?1 ORDER BY t.created_at DESC LIMIT 1",
                params![recording_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(|_| "Transcrição não encontrada.".to_string())?;

        let (pn, pb) = conn
            .query_row(
                "SELECT name, body FROM prompts WHERE id = ?1",
                params![prompt_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| "Prompt não encontrado.".to_string())?;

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
            participants: participants.unwrap_or_else(|| "Não informado".into()),
        },
    );

    let generated = providers::run_llm_prompt(&provider, &rendered)
        .await
        .map_err(|e| e.to_string())?;

    let doc_id = Uuid::new_v4().to_string();
    let doc_filename = format!(
        "{}_{}_{}.md",
        Local::now().format("%Y-%m-%d_%H-%M"),
        title.replace(' ', "-"),
        prompt_name.replace(' ', "-")
    );
    let doc_path = st.cfg.documents_dir.join(doc_filename);
    std::fs::write(&doc_path, &generated).map_err(|e| e.to_string())?;

    {
        let conn = st.db.lock().map_err(|e| e.to_string())?;
        let _ = conn.execute(
            "INSERT INTO documents (id, recording_id, prompt_id, title, content, output_path, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                doc_id,
                recording_id,
                prompt_id,
                prompt_name,
                generated,
                doc_path.to_string_lossy().to_string(),
                Local::now().to_rfc3339()
            ],
        );
    }

    Ok(serde_json::json!({
        "document_id": doc_id,
        "content": generated,
        "output_path": doc_path
    }))
}

#[tauri::command]
fn export_recording(st: State<'_, AppState>, recording_id: String, format: String) -> Result<String, String> {
    let (title, text): (String, String) = {
        let conn = st.db.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT r.title, t.text_plain FROM recordings r
             JOIN transcriptions t ON t.recording_id = r.id
             WHERE r.id = ?1 ORDER BY t.created_at DESC LIMIT 1",
            params![recording_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "Transcrição não encontrada para esta gravação.".to_string())?
    };

    let filename = format!(
        "{}_{}.{}",
        Local::now().format("%Y-%m-%d_%H-%M"),
        title.replace(' ', "-"),
        format.to_lowercase()
    );
    let dest = st.cfg.documents_dir.join(filename);
    export::export_content(&format, &title, &text, &[], &dest).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
fn search_fts(st: State<'_, AppState>, query: String) -> Result<Vec<serde_json::Value>, String> {
    let conn = st.db.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT recording_id, title, snippet(search_index, 2, '[', ']', '...', 18)
             FROM search_index WHERE search_index MATCH ?1 LIMIT 30",
        )
        .map_err(|e| e.to_string())?;

    let results = stmt
        .query_map(params![query], |r| {
            Ok(serde_json::json!({
                "recording_id": r.get::<_, String>(0)?,
                "title": r.get::<_, String>(1)?,
                "snippet": r.get::<_, String>(2)?
            }))
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(results)
}

#[tauri::command]
fn start_record(st: State<'_, AppState>) -> Result<String, String> {
    let mut guard = st.active_rec.lock().map_err(|e| e.to_string())?;
    if guard.is_some() {
        return Err("Já existe uma gravação em andamento.".into());
    }
    let rec = recorder::start_mic_recording(&st.cfg.audio_dir).map_err(|e| e.to_string())?;
    let path_str = rec.output_path.to_string_lossy().to_string();
    *guard = Some(rec);
    Ok(path_str)
}

#[tauri::command]
async fn stop_record(st: State<'_, AppState>) -> Result<String, String> {
    let rec = {
        let mut guard = st.active_rec.lock().map_err(|e| e.to_string())?;
        guard.take().ok_or("Nenhuma gravação ativa.")?
    };
    rec.stop_flag.store(true, std::sync::atomic::Ordering::Relaxed);
    tokio::time::sleep(Duration::from_millis(250)).await;
    Ok(rec.output_path.to_string_lossy().to_string())
}

#[tauri::command]
fn save_api_key(provider: String, api_key: String) -> Result<(), String> {
    secrets::set_api_key(&provider, &api_key).map_err(|e| e.to_string())
}

#[tauri::command]
async fn scan_devices() -> Result<Vec<DeviceInfo>, String> {
    let mut all = Vec::new();
    if let Ok(usb) = UsbStorageAdapter.discover().await {
        all.extend(usb);
    }
    if let Ok(ble) = BleAdapter.discover().await {
        all.extend(ble);
    }
    Ok(all)
}

#[tauri::command]
async fn list_device_files(st: State<'_, AppState>, device_id: String) -> Result<Vec<DeviceFile>, String> {
    let mut files = if device_id.starts_with("usb:") {
        UsbStorageAdapter.list_files(&device_id).await.map_err(|e| e.to_string())?
    } else {
        BleAdapter.list_files(&device_id).await.map_err(|e| e.to_string())?
    };

    let conn = st.db.lock().map_err(|e| e.to_string())?;
    for f in &mut files {
        if let Ok(hash) = audio::compute_sha256(Path::new(&f.path)) {
            let exists: i64 = conn
                .query_row("SELECT COUNT(1) FROM recordings WHERE sha256 = ?1", params![hash], |r| r.get(0))
                .unwrap_or(0);
            f.already_imported = exists > 0;
        }
    }
    Ok(files)
}

#[tauri::command]
fn transfer_device_file(st: State<'_, AppState>, device_id: String, file_path: String) -> Result<Recording, String> {
    let src = if device_id.starts_with("usb:") { "usb" } else { "bluetooth" };
    import_recording(st, file_path, Some(src.to_string()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cfg = AppConfig::init().expect("Falha ao inicializar pastas do VOX");
    let conn = db::init_db(&cfg.db_path).expect("Falha ao inicializar SQLite do VOX");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            cfg,
            db: Mutex::new(conn),
            active_rec: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            list_recordings,
            import_recording,
            delete_recording,
            get_latest_transcription,
            transcribe_local,
            list_prompts,
            create_prompt,
            apply_prompt,
            export_recording,
            search_fts,
            start_record,
            stop_record,
            save_api_key,
            scan_devices,
            list_device_files,
            transfer_device_file,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar aplicativo VOX");
}
