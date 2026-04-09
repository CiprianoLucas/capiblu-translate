// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod language;
mod openai;
mod settings;

use language::{LanguageRuntimeState, LanguageStateSnapshot, SharedLanguageState};
use openai::{translate_user_text, TranslationOutput};
use reqwest::Client;
use serde::Serialize;
use settings::{load_settings, save_openai_api_key};
use std::sync::{Arc, Mutex};
use tauri::Manager;

type SharedOpenAiToken = Arc<Mutex<Option<String>>>;

#[derive(Debug, Clone, Serialize)]
struct OpenAiTokenStatus {
  configured: bool,
  source: String,
}

fn resolve_openai_api_key(openai_token_state: &tauri::State<'_, SharedOpenAiToken>) -> Result<String, String> {
  let saved = openai_token_state
    .lock()
    .map_err(|_| "Falha ao ler token OpenAI salvo".to_string())?
    .clone();

  if let Some(token) = saved {
    let trimmed = token.trim();
    if !trimmed.is_empty() {
      return Ok(trimmed.to_string());
    }
  }

  if let Ok(env_key) = std::env::var("OPENAI_API_KEY") {
    let trimmed = env_key.trim();
    if !trimmed.is_empty() {
      return Ok(trimmed.to_string());
    }
  }

  Err(
    "Token OpenAI nao configurado. Clique no botao Token OpenAI para salvar um token nesta instalacao."
      .to_string(),
  )
}

fn build_openai_token_status(saved_token: Option<String>) -> OpenAiTokenStatus {
  if let Some(token) = saved_token {
    if !token.trim().is_empty() {
      return OpenAiTokenStatus {
        configured: true,
        source: "saved".to_string(),
      };
    }
  }

  if let Ok(env_key) = std::env::var("OPENAI_API_KEY") {
    if !env_key.trim().is_empty() {
      return OpenAiTokenStatus {
        configured: true,
        source: "env".to_string(),
      };
    }
  }

  OpenAiTokenStatus {
    configured: false,
    source: "missing".to_string(),
  }
}

#[tauri::command]
async fn translate_user_input(
  text: String,
  app_handle: tauri::AppHandle,
  language_state: tauri::State<'_, SharedLanguageState>,
  openai_token_state: tauri::State<'_, SharedOpenAiToken>,
) -> Result<TranslationOutput, String> {
  let target_language = {
    let state = language_state
      .lock()
      .map_err(|_| "Falha ao ler estado de idioma".to_string())?;
    state.snapshot().reply_target_language
  };
  let api_key = resolve_openai_api_key(&openai_token_state)?;

  let client = Client::new();
  let output = translate_user_text(&client, &text, &target_language, &api_key)
    .await
    .map_err(|error| format!("Erro na traducao: {error:#}"))?;

  app_handle
    .emit_all("openai_response", output.trace.clone())
    .map_err(|error| format!("Falha ao emitir evento openai_response (translate): {error}"))?;

  Ok(output.parsed)
}

#[tauri::command]
fn set_language_mode(
  mode: String,
  manual_language: Option<String>,
  language_state: tauri::State<'_, SharedLanguageState>,
) -> Result<LanguageStateSnapshot, String> {
  let mut state = language_state
    .lock()
    .map_err(|_| "Falha ao atualizar estado de idioma".to_string())?;

  state.set_mode(&mode, manual_language)
}

#[tauri::command]
fn get_language_state(
  language_state: tauri::State<'_, SharedLanguageState>,
) -> Result<LanguageStateSnapshot, String> {
  let state = language_state
    .lock()
    .map_err(|_| "Falha ao ler estado de idioma".to_string())?;

  Ok(state.snapshot())
}

#[tauri::command]
fn get_openai_token_status(
  openai_token_state: tauri::State<'_, SharedOpenAiToken>,
) -> Result<OpenAiTokenStatus, String> {
  let saved = openai_token_state
    .lock()
    .map_err(|_| "Falha ao ler token OpenAI salvo".to_string())?
    .clone();

  Ok(build_openai_token_status(saved))
}

#[tauri::command]
fn set_openai_token(
  app_handle: tauri::AppHandle,
  token: String,
  openai_token_state: tauri::State<'_, SharedOpenAiToken>,
) -> Result<OpenAiTokenStatus, String> {
  let normalized = token.trim().to_string();
  let next_token = if normalized.is_empty() {
    None
  } else {
    Some(normalized)
  };

  save_openai_api_key(&app_handle, next_token.clone())
    .map_err(|error| format!("Falha ao salvar token OpenAI: {error:#}"))?;

  {
    let mut saved = openai_token_state
      .lock()
      .map_err(|_| "Falha ao atualizar token OpenAI salvo".to_string())?;
    *saved = next_token;
  }

  let current = openai_token_state
    .lock()
    .map_err(|_| "Falha ao ler token OpenAI salvo".to_string())?
    .clone();
  Ok(build_openai_token_status(current))
}

#[tauri::command]
fn set_scanner_clickthrough(
  app_handle: tauri::AppHandle,
  enabled: bool,
) -> Result<(), String> {
  let scanner_window = app_handle
    .get_window("scanner_window")
    .ok_or_else(|| "scanner_window nao encontrada".to_string())?;

  if enabled {
    scanner_window
      .set_ignore_cursor_events(true)
      .map_err(|error| format!("Falha ao ativar click-through da scanner_window: {error}"))?;
    // Fallback pragmatico para garantir selecao no app de fundo quando click-through
    // nao se comporta como esperado em alguns cenarios do Windows.
    if let Err(error) = scanner_window.hide() {
      eprintln!("[scanner] aviso: nao foi possivel ocultar scanner no modo selecionar: {error}");
    }
  } else {
    if let Err(error) = scanner_window.show() {
      eprintln!("[scanner] aviso: nao foi possivel exibir scanner no modo ajuste: {error}");
    }

    scanner_window
      .set_ignore_cursor_events(false)
      .map_err(|error| format!("Falha ao desativar click-through da scanner_window: {error}"))?;
  }

  Ok(())
}

#[tauri::command]
async fn translate_chat_now(
  app_handle: tauri::AppHandle,
  language_state: tauri::State<'_, SharedLanguageState>,
  openai_token_state: tauri::State<'_, SharedOpenAiToken>,
) -> Result<(), String> {
  let api_key = resolve_openai_api_key(&openai_token_state)?;
  capture::capture_and_emit_once(&app_handle, &language_state.inner().clone(), &api_key)
    .await
    .map_err(|error| format!("Erro ao traduzir chat via captura: {error:#}"))
}

fn main() {
  let _ = dotenvy::dotenv();
  let shared_language_state: SharedLanguageState =
    Arc::new(Mutex::new(LanguageRuntimeState::default()));
  let shared_openai_token: SharedOpenAiToken = Arc::new(Mutex::new(None));
  let shared_openai_token_for_setup = shared_openai_token.clone();

  tauri::Builder::default()
    .manage(shared_language_state.clone())
    .manage(shared_openai_token.clone())
    .invoke_handler(tauri::generate_handler![
      translate_user_input,
      translate_chat_now,
      set_language_mode,
      get_language_state,
      get_openai_token_status,
      set_openai_token,
      set_scanner_clickthrough
    ])
    .setup(move |app| {
      let app_handle = app.app_handle();
      match load_settings(&app_handle) {
        Ok(settings) => {
          if let Ok(mut state) = shared_openai_token_for_setup.lock() {
            *state = settings.openai_api_key;
          } else {
            eprintln!("[setup] nao foi possivel inicializar token OpenAI salvo");
          }
        }
        Err(error) => {
          eprintln!("[setup] falha ao carregar configuracoes do app: {error:#}");
        }
      }

      if let Some(scanner_window) = app.get_window("scanner_window") {
        if let Err(error) = scanner_window.set_ignore_cursor_events(false) {
          eprintln!("[setup] nao foi possivel liberar interacao do scanner: {error}");
        }
      } else {
        eprintln!("[setup] scanner_window nao foi encontrada");
      }

      Ok(())
    })
    .on_window_event(|event| {
      if event.window().label() == "control_window" {
        if let tauri::WindowEvent::CloseRequested { .. } = event.event() {
          let app_handle = event.window().app_handle();
          if let Some(scanner_window) = app_handle.get_window("scanner_window") {
            if let Err(error) = scanner_window.close() {
              eprintln!("[window] falha ao fechar scanner_window: {error}");
            }
          }

          app_handle.exit(0);
        }
      }
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
