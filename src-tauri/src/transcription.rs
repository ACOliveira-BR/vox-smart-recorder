use crate::audio::prepare_wav_for_whisper;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Segment {
    pub start: String,
    pub end: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TranscriptionResult {
    pub text_plain: String,
    pub segments: Vec<Segment>,
    pub json_path: PathBuf,
    pub md_path: PathBuf,
}

pub fn run_whisper_cpp(
    audio_path: &Path,
    model_path: &Path,
    language: &str,
    output_dir: &Path,
    base_name: &str,
) -> Result<TranscriptionResult> {
    if !model_path.exists() {
        bail!(
            "Modelo Whisper não encontrado em {}. Baixe o modelo (ex.: ggml-small.bin) antes de transcrever.",
            model_path.display()
        );
    }

    let temp_wav = output_dir.join(format!("{}_tmp16k.wav", base_name));
    prepare_wav_for_whisper(audio_path, &temp_wav)?;

    let out_prefix = output_dir.join(base_name);
    let whisper_bin = std::env::var("VOX_WHISPER_BIN").unwrap_or_else(|_| "whisper-cli".to_string());

    let status = Command::new(&whisper_bin)
        .arg("-m")
        .arg(model_path)
        .arg("-f")
        .arg(&temp_wav)
        .arg("-l")
        .arg(language)
        .arg("-oj")
        .arg("-of")
        .arg(&out_prefix)
        .status()
        .with_context(|| format!("Falha ao executar '{}'. Verifique se o whisper.cpp está no PATH.", whisper_bin))?;

    let _ = fs::remove_file(&temp_wav);

    if !status.success() {
        bail!("whisper-cli retornou erro durante a transcrição.");
    }

    let json_path = output_dir.join(format!("{}.json", base_name));
    let raw_json = fs::read_to_string(&json_path)?;
    let parsed: serde_json::Value = serde_json::from_str(&raw_json)?;

    let mut segments = Vec::new();
    let mut full_text = String::new();
    let mut md_content = format!("# Transcrição — {}\n\n", base_name);

    if let Some(items) = parsed["transcription"].as_array() {
        for item in items {
            let start = item["timestamps"]["from"].as_str().unwrap_or("00:00:00,000").to_string();
            let end = item["timestamps"]["to"].as_str().unwrap_or("00:00:00,000").to_string();
            let text = item["text"].as_str().unwrap_or("").trim().to_string();

            if !text.is_empty() {
                full_text.push_str(&text);
                full_text.push(' ');
                md_content.push_str(&format!("- **[{} → {}]** {}\n", start, end, text));
                segments.push(Segment { start, end, text });
            }
        }
    }

    let md_path = output_dir.join(format!("{}.md", base_name));
    fs::write(&md_path, &md_content)?;

    Ok(TranscriptionResult {
        text_plain: full_text.trim().to_string(),
        segments,
        json_path,
        md_path,
    })
}
