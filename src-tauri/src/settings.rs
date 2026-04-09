use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const SETTINGS_FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    #[serde(default)]
    pub openai_api_key: Option<String>,
}

fn settings_file_path(app_handle: &tauri::AppHandle) -> Result<PathBuf> {
    let config_dir = tauri::api::path::app_config_dir(&app_handle.config())
        .ok_or_else(|| anyhow::anyhow!("Nao foi possivel resolver diretorio de configuracao"))?;

    fs::create_dir_all(&config_dir).context("Falha ao criar diretorio de configuracao do app")?;
    Ok(config_dir.join(SETTINGS_FILE_NAME))
}

pub fn load_settings(app_handle: &tauri::AppHandle) -> Result<AppSettings> {
    let file_path = settings_file_path(app_handle)?;
    if !file_path.exists() {
        return Ok(AppSettings::default());
    }

    let content = fs::read_to_string(&file_path)
        .with_context(|| format!("Falha ao ler configuracoes em {}", file_path.display()))?;
    if content.trim().is_empty() {
        return Ok(AppSettings::default());
    }

    serde_json::from_str::<AppSettings>(&content)
        .with_context(|| format!("Falha ao interpretar configuracoes em {}", file_path.display()))
}

pub fn save_openai_api_key(app_handle: &tauri::AppHandle, api_key: Option<String>) -> Result<()> {
    let file_path = settings_file_path(app_handle)?;
    let settings = AppSettings {
        openai_api_key: api_key,
    };
    let payload =
        serde_json::to_string_pretty(&settings).context("Falha ao serializar configuracoes")?;

    fs::write(&file_path, payload)
        .with_context(|| format!("Falha ao salvar configuracoes em {}", file_path.display()))?;
    Ok(())
}
