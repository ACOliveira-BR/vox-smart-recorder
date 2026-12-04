use crate::secrets::get_api_key;
use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde_json::Value;

pub async fn run_llm_prompt(provider: &str, prompt_text: &str) -> Result<String> {
    let api_key = get_api_key(provider)?
        .with_context(|| format!("API Key não configurada para '{}'. Cadastre na aba Configurações.", provider))?;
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
            if res.status().as_u16() == 429 {
                bail!("Cota gratuita do Google Gemini atingida. Troque de provedor ou aguarde.");
            }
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
            if res.status().as_u16() == 429 {
                bail!("Limite de requisições atingido no provedor.");
            }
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
