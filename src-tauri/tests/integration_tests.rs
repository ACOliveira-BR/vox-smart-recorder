use std::fs;
use tempfile::tempdir;

#[test]
fn test_db_initialization_and_default_prompts() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("vox_test.db");
    let conn = vox_app_lib::db::init_db(&db_path).expect("Falha ao inicializar SQLite");

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM prompts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 10);
}

#[test]
fn test_prompt_variable_rendering() {
    let template = "Ata de {{filename}} ({{date}}) - Participantes: {{participants}}\n{{transcription}}";
    let ctx = vox_app_lib::prompts::PromptContext {
        transcription: "Decidiu-se aprovar o edital.".into(),
        filename: "Reuniao-Comite".into(),
        date: "2026-12-04".into(),
        duration: "120s".into(),
        language: "pt".into(),
        participants: "Equipe Técnica".into(),
    };

    let rendered = vox_app_lib::prompts::render_prompt(template, &ctx);
    assert!(rendered.contains("Reuniao-Comite"));
    assert!(!rendered.contains("{{"));
}

#[test]
fn test_export_all_formats() {
    let dir = tempdir().unwrap();
    let segments = vec![vox_app_lib::transcription::Segment {
        start: "00:00:00,000".into(),
        end: "00:00:04,500".into(),
        text: "Teste de transcrição local no VOX.".into(),
    }];

    for ext in ["txt", "md", "json", "srt", "vtt", "docx", "pdf"] {
        let out = dir.path().join(format!("saida.{}", ext));
        vox_app_lib::export::export_content(
            ext,
            "Teste VOX",
            "Teste de transcrição local no VOX.",
            &segments,
            &out,
        )
        .unwrap();
        assert!(fs::metadata(&out).unwrap().len() > 0);
    }
}
