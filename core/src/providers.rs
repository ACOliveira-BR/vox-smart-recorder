use crate::secrets::get_api_key;
use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::{multipart, Client};
use serde_json::Value;
use std::fs;
use std::path::Path;

pub async fn transcribe_online(
    provider: &str,
    audio_path: &Path,
    language: &str,
    user_confirmed: bool,
) -> Result<String> {
    if !user_confirmed {
        bail!("Envio bloqueado: é necessária autorização explícita antes de enviar áudio para '{}'.", provider);
    }

    let api_key = get_api_key(provider)?
        .with_context(|| format!("API Key não configurada para o provedor '{}'.", provider))?;

    match provider.to_lowercase().as_str() {
        "groq" => transcribe_openai_compat(
            "https://api.groq.com/openai/v1/audio/transcriptions",
            &api_key,
            "whisper-large-v3-turbo",
            audio_path,
            language,
        )
        .await,
        "openai" => transcribe_openai_compat(
            "https://api.openai.com/v1/audio/transcriptions",
            &api_key,
            "whisper-1",
            audio_path,
            language,
        )
        .await,
        "gemini" => transcribe_gemini(&api_key, audio_path, language).await,
        other => bail!("Provedor online não suportado: {}", other),
    }
}

async fn transcribe_openai_compat(
    url: &str,
    api_key: &str,
    model: &str,
    audio_path: &Path,
    language: &str,
) -> Result<String> {
    let bytes = fs::read(audio_path)?;
    let filename = audio_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("audio.mp3")
        .to_string();

    let part = multipart::Part::bytes(bytes).file_name(filename);
    let form = multipart::Form::new()
        .part("file", part)
        .text("model", model.to_string())
        .text("language", language.to_string());

    let client = Client::new();
    let res = client
        .post(url)
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await?;

    if res.status().as_u16() == 429 {
        bail!("Limite de requisições ou cota atingida no provedor. Tente novamente mais tarde ou use o modo local.");
    }
    if !res.status().is_success() {
        bail!("Erro da API ({}): {}", res.status(), res.text().await.unwrap_or_default());
    }

    let json: Value = res.json().await?;
    Ok(json["text"].as_str().unwrap_or("").trim().to_string())
}

async fn transcribe_gemini(api_key: &str, audio_path: &Path, language: &str) -> Result<String> {
    let bytes = fs::read(audio_path)?;
    let encoded = STANDARD.encode(&bytes);
    let mime = match audio_path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "audio/mpeg",
    };

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash:generateContent?key={}",
        api_key
    );

    let payload = serde_json::json!({
        "contents": [{
            "parts": [
                { "text": format!("Transcreva fielmente o áudio abaixo no idioma '{}', sem adicionar comentários extras.", language) },
                { "inline_data": { "mime_type": mime, "data": encoded } }
            ]
        }]
    });

    let client = Client::new();
    let res = client.post(&url).json(&payload).send().await?;

    if res.status().as_u16() == 429 {
        bail!("Cota gratuita do Google Gemini atingida. Troque de provedor ou use whisper.cpp local.");
    }
    if !res.status().is_success() {
        bail!("Erro na Gemini API ({}): {}", res.status(), res.text().await.unwrap_or_default());
    }

    let json: Value = res.json().await?;
    let text = json["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    Ok(text)
}

pub async fn run_llm_prompt(provider: &str, prompt_text: &str) -> Result<String> {
    let api_key = get_api_key(provider)?
        .with_context(|| format!("API Key não configurada para '{}'.", provider))?;
    let client = Client::new();

    match provider.to_lowercase().as_str() {
        "gemini" => {
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash:generateContent?key={}",
                api_key
            );
            let res = client
                .post(&url)
                .json(&serde_json::json!({
                    "contents": [{ "parts": [{ "text": prompt_text }] }]
                }))
                .send()
                .await?;
            let json: Value = res.json().await?;
            Ok(json["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string())
        }
        "groq" | "openai" => {
            let (url, model) = if provider == "groq" {
                ("https://api.groq.com/openai/v1/chat/completions", "llama-3.3-70b-versatile")
            } else {
                ("https://api.openai.com/v1/chat/completions", "gpt-4o-mini")
            };
            let res = client
                .post(url)
                .bearer_auth(api_key)
                .json(&serde_json::json!({
                    "model": model,
                    "messages": [{ "role": "user", "content": prompt_text }]
                }))
                .send()
                .await?;
            let json: Value = res.json().await?;
            Ok(json["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string())
        }
        other => bail!("Provedor LLM não suportado: {}", other),
    }
}
