use std::fs;
use tempfile::tempdir;

#[test]
fn test_db_initialization_and_default_prompts() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("vox_test.db");
    let conn = vox_core::db::init_db(&db_path).expect("Falha ao inicializar SQLite");

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM prompts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 10, "Os 10 prompts padrão devem ser carregados automaticamente");
}

#[test]
fn test_prompt_variable_rendering() {
    let template = "Ata de {{filename}} ({{date}}) - Participantes: {{participants}}\n{{transcription}}";
    let ctx = vox_core::prompts::PromptContext {
        transcription: "Decidiu-se aprovar o edital.".into(),
        filename: "Reuniao-Comite".into(),
        date: "2026-12-04".into(),
        duration: "120s".into(),
        language: "pt".into(),
        participants: "Equipe Técnica".into(),
    };

    let rendered = vox_core::prompts::render_prompt(template, &ctx);
    assert!(rendered.contains("Reuniao-Comite"));
    assert!(rendered.contains("Decidiu-se aprovar o edital."));
    assert!(!rendered.contains("{{"));
}

#[test]
fn test_export_all_formats() {
    let dir = tempdir().unwrap();
    let segments = vec![vox_core::transcription::Segment {
        start: "00:00:00,000".into(),
        end: "00:00:04,500".into(),
        text: "Teste de transcrição local no VOX.".into(),
    }];

    for ext in ["txt", "md", "json", "srt", "vtt", "docx", "pdf"] {
        let out = dir.path().join(format!("saida.{}", ext));
        vox_core::export::export_content(
            ext,
            "Teste VOX",
            "Teste de transcrição local no VOX.",
            &segments,
            &out,
        )
        .unwrap_or_else(|e| panic!("Falha ao exportar {}: {}", ext, e));

        let meta = fs::metadata(&out).unwrap();
        assert!(meta.len() > 0, "Arquivo {} exportado está vazio", ext);
    }
}
