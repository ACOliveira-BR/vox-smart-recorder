use anyhow::{bail, Context, Result};
use chrono::Local;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct ImportedAudio {
    pub stored_path: PathBuf,
    pub sha256: String,
    pub format: String,
    pub size_bytes: u64,
    pub duration_secs: f64,
}

pub fn compute_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn probe_duration_secs(path: &Path) -> f64 {
    let output = Command::new("ffprobe")
        .args([
            "-v", "error",
            "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output();

    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

pub fn import_audio_file(src: &Path, audio_dir: &Path) -> Result<ImportedAudio> {
    if !src.exists() {
        bail!("Arquivo de áudio não encontrado: {}", src.display());
    }

    let sha256 = compute_sha256(src)?;
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin")
        .to_lowercase();

    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("gravacao")
        .replace(' ', "-");

    let timestamp = Local::now().format("%Y-%m-%d_%H-%M");
    let dest_name = format!("{}_{}.{}", timestamp, stem, ext);
    let stored_path = audio_dir.join(dest_name);

    fs::copy(src, &stored_path).context("Falha ao copiar arquivo original para VOX/Audio")?;

    let size_bytes = fs::metadata(&stored_path)?.len();
    let duration_secs = probe_duration_secs(&stored_path);

    Ok(ImportedAudio {
        stored_path,
        sha256,
        format: ext,
        size_bytes,
        duration_secs,
    })
}

pub fn prepare_wav_for_whisper(original: &Path, temp_wav: &Path) -> Result<()> {
    let status = Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(original)
        .args(["-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le"])
        .arg(temp_wav)
        .status()
        .context("FFmpeg não encontrado no PATH")?;

    if !status.success() {
        bail!("FFmpeg falhou ao converter áudio para 16kHz mono WAV");
    }
    Ok(())
}
