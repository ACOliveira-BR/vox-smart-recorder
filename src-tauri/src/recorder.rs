use anyhow::{anyhow, Result};
use chrono::Local;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use hound::{SampleFormat, WavSpec, WavWriter};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

pub struct ActiveRecording {
    pub stop_flag: Arc<AtomicBool>,
    pub output_path: PathBuf,
}

pub fn start_mic_recording(audio_dir: &Path) -> Result<ActiveRecording> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| anyhow!("Nenhum microfone disponível encontrado."))?;

    let config = device.default_input_config()?;
    let spec = WavSpec {
        channels: config.channels(),
        sample_rate: config.sample_rate().0,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };

    let filename = format!("{}_Microfone.wav", Local::now().format("%Y-%m-%d_%H-%M-%S"));
    let output_path = audio_dir.join(filename);
    let writer = Arc::new(Mutex::new(Some(WavWriter::create(&output_path, spec)?)));

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop_flag);
    let writer_clone = Arc::clone(&writer);

    std::thread::spawn(move || {
        let stream = device.build_input_stream(
            &config.into(),
            move |data: &[f32], _| {
                if let Ok(mut guard) = writer_clone.lock() {
                    if let Some(w) = guard.as_mut() {
                        for &sample in data {
                            let s = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            let _ = w.write_sample(s);
                        }
                    }
                }
            },
            |err| eprintln!("Erro na captura de áudio: {}", err),
            None,
        );

        if let Ok(stream) = stream {
            let _ = stream.play();
            while !stop_clone.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            drop(stream);
        }

        if let Ok(mut guard) = writer.lock() {
            if let Some(w) = guard.take() {
                let _ = w.finalize();
            }
        }
    });

    Ok(ActiveRecording {
        stop_flag,
        output_path,
    })
}
