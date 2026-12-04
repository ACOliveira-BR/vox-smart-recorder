use super::{is_supported_audio, DeviceAdapter, DeviceFile, DeviceInfo};
use crate::audio::import_audio_file;
use anyhow::Result;
use async_trait::async_trait;
use std::path::{Path, PathBuf};
use sysinfo::Disks;
use walkdir::WalkDir;

pub struct UsbStorageAdapter;

#[async_trait]
impl DeviceAdapter for UsbStorageAdapter {
    async fn discover(&self) -> Result<Vec<DeviceInfo>> {
        let disks = Disks::new_with_refreshed_list();
        let mut devices = Vec::new();

        for disk in &disks {
            if disk.is_removable() {
                let mount = disk.mount_point().to_string_lossy().to_string();
                let label = disk.name().to_string_lossy().to_string();
                let name = if label.is_empty() {
                    format!("Unidade Removível ({})", mount)
                } else {
                    format!("{} ({})", label, mount)
                };

                devices.push(DeviceInfo {
                    id: format!("usb:{}", mount),
                    name,
                    adapter_type: "usb_storage".into(),
                    connected: true,
                    battery_percent: None,
                    supports_direct_transfer: true,
                    limitation_note: None,
                });
            }
        }
        Ok(devices)
    }

    async fn list_files(&self, device_id: &str) -> Result<Vec<DeviceFile>> {
        let mount_path = device_id.trim_start_matches("usb:");
        let mut files = Vec::new();

        for entry in WalkDir::new(mount_path).max_depth(4).into_iter().filter_map(Result::ok) {
            let path = entry.path();
            if path.is_file() && is_supported_audio(path) {
                let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("audio").to_string();
                files.push(DeviceFile {
                    id: path.to_string_lossy().to_string(),
                    name,
                    path: path.to_string_lossy().to_string(),
                    size_bytes,
                    already_imported: false,
                });
            }
        }
        Ok(files)
    }

    async fn transfer_file(&self, file_path: &str, dest_audio_dir: &Path) -> Result<PathBuf> {
        let imported = import_audio_file(Path::new(file_path), dest_audio_dir)?;
        Ok(imported.stored_path)
    }
}
