use super::{DeviceAdapter, DeviceFile, DeviceInfo};
use anyhow::{bail, Result};
use async_trait::async_trait;
use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::Manager;
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

const BATTERY_LEVEL_CHAR_UUID: Uuid = Uuid::from_u128(0x00002a19_0000_1000_8000_00805f9b34fb);

pub struct BleAdapter;

#[async_trait]
impl DeviceAdapter for BleAdapter {
    async fn discover(&self) -> Result<Vec<DeviceInfo>> {
        let manager = Manager::new().await?;
        let adapters = manager.adapters().await?;
        let Some(central) = adapters.into_iter().next() else {
            return Ok(vec![]);
        };

        central.start_scan(ScanFilter::default()).await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let _ = central.stop_scan().await;

        let mut devices = Vec::new();
        for p in central.peripherals().await? {
            if let Ok(Some(props)) = p.properties().await {
                let name = match props.local_name {
                    Some(n) if !n.trim().is_empty() => n,
                    _ => continue,
                };

                let connected = p.is_connected().await.unwrap_or(false);
                let mut battery_percent = None;

                if connected {
                    if p.discover_services().await.is_ok() {
                        if let Some(ch) = p.characteristics().into_iter().find(|c| c.uuid == BATTERY_LEVEL_CHAR_UUID) {
                            if let Ok(bytes) = p.read(&ch).await {
                                battery_percent = bytes.first().copied();
                            }
                        }
                    }
                }

                devices.push(DeviceInfo {
                    id: format!("ble:{}", p.id()),
                    name,
                    adapter_type: "ble".into(),
                    connected,
                    battery_percent,
                    supports_direct_transfer: false,
                    limitation_note: Some(
                        "Bluetooth LE não possui protocolo universal de transferência de áudio. Conecte via USB ou use uma Pasta Sincronizada.".into(),
                    ),
                });
            }
        }
        Ok(devices)
    }

    async fn list_files(&self, _device_id: &str) -> Result<Vec<DeviceFile>> {
        bail!("Transferência direta via BLE não é suportada por este dispositivo. Utilize USB ou Pasta Sincronizada.")
    }

    async fn transfer_file(&self, _file_path: &str, _dest_audio_dir: &Path) -> Result<PathBuf> {
        bail!("Transferência direta via BLE não é suportada por este dispositivo.")
    }
}
