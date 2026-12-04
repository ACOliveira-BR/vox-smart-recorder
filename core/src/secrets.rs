use anyhow::{Context, Result};
use keyring::Entry;

const SERVICE_NAME: &str = "vox-smart-recorder";

pub fn set_api_key(provider: &str, api_key: &str) -> Result<()> {
    let entry = Entry::new(SERVICE_NAME, provider)?;
    entry
        .set_password(api_key)
        .with_context(|| format!("Falha ao salvar chave do provedor '{}'", provider))
}

pub fn get_api_key(provider: &str) -> Result<Option<String>> {
    let entry = Entry::new(SERVICE_NAME, provider)?;
    match entry.get_password() {
        Ok(key) if !key.trim().is_empty() => Ok(Some(key)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn delete_api_key(provider: &str) -> Result<()> {
    let entry = Entry::new(SERVICE_NAME, provider)?;
    let _ = entry.delete_credential();
    Ok(())
}
