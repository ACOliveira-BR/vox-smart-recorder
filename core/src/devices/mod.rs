pub mod ble;
pub mod usb_storage;
pub mod watch_folder;

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub adapter_type: String,
    pub connected: bool,
    pub battery_percent: Option<u8>,
    pub supports_direct_transfer: bool,
    pub limitation_note: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DeviceFile {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub already_imported: bool,
}

#[async_trait]
pub trait DeviceAdapter: Send + Sync {
    async fn discover(&self) -> Result<Vec<DeviceInfo>>;
    async fn list_files(&self, device_id: &str) -> Result<Vec<DeviceFile>>;
    async fn transfer_file(&self, file_path: &str, dest_audio_dir: &Path) -> Result<std::path::PathBuf>;
}

pub fn is_supported_audio(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()).as_deref(),
        Some("mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "opus")
    )
}
