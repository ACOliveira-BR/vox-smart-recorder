use anyhow::Result;
use directories::UserDirs;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub base_dir: PathBuf,
    pub audio_dir: PathBuf,
    pub transcriptions_dir: PathBuf,
    pub documents_dir: PathBuf,
    pub prompts_dir: PathBuf,
    pub models_dir: PathBuf,
    pub db_path: PathBuf,
}

impl AppConfig {
    pub fn init() -> Result<Self> {
        let base_dir = std::env::var("VOX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                UserDirs::new()
                    .and_then(|u| u.document_dir().map(|d| d.join("VOX")))
                    .unwrap_or_else(|| PathBuf::from("./VOX"))
            });

        let audio_dir = base_dir.join("Audio");
        let transcriptions_dir = base_dir.join("Transcriptions");
        let documents_dir = base_dir.join("Documents");
        let prompts_dir = base_dir.join("Prompts");
        let models_dir = base_dir.join("Models");
        let db_dir = base_dir.join("Database");

        for dir in [
            &base_dir,
            &audio_dir,
            &transcriptions_dir,
            &documents_dir,
            &prompts_dir,
            &models_dir,
            &db_dir,
        ] {
            fs::create_dir_all(dir)?;
        }

        Ok(Self {
            db_path: db_dir.join("vox.db"),
            base_dir,
            audio_dir,
            transcriptions_dir,
            documents_dir,
            prompts_dir,
            models_dir,
        })
    }
}
