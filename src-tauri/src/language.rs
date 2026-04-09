use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

pub const MODE_AUTO: &str = "auto";
pub const MODE_MANUAL: &str = "manual";
pub const DEFAULT_CHAT_LANGUAGE: &str = "pt-BR";
pub const DEFAULT_REPLY_TARGET_LANGUAGE: &str = "en";

#[derive(Debug, Clone)]
pub struct LanguageRuntimeState {
    pub mode: String,
    pub manual_language: Option<String>,
    pub detected_chat_language: Option<String>,
}

impl Default for LanguageRuntimeState {
    fn default() -> Self {
        Self {
            mode: MODE_AUTO.to_string(),
            manual_language: None,
            detected_chat_language: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageStateSnapshot {
    pub mode: String,
    pub manual_language: Option<String>,
    pub detected_chat_language: Option<String>,
    pub applied_chat_language: String,
    pub reply_target_language: String,
}

pub type SharedLanguageState = Arc<Mutex<LanguageRuntimeState>>;

pub fn normalize_language(language: &str) -> Option<String> {
    let normalized = language.trim();
    if normalized.is_empty() {
        None
    } else {
        Some(normalized.to_string())
    }
}

impl LanguageRuntimeState {
    pub fn set_mode(
        &mut self,
        mode: &str,
        manual_language: Option<String>,
    ) -> Result<LanguageStateSnapshot, String> {
        match mode {
            MODE_AUTO => {
                self.mode = MODE_AUTO.to_string();
                self.manual_language = None;
            }
            MODE_MANUAL => {
                let normalized = manual_language
                    .as_deref()
                    .and_then(normalize_language)
                    .ok_or_else(|| "Idioma manual obrigatorio no modo manual".to_string())?;

                self.mode = MODE_MANUAL.to_string();
                self.manual_language = Some(normalized);
            }
            _ => return Err("Modo invalido. Use auto ou manual".to_string()),
        }

        Ok(self.snapshot())
    }

    pub fn update_detected_chat_language(&mut self, detected_chat_language: &str) {
        if let Some(normalized) = normalize_language(detected_chat_language) {
            self.detected_chat_language = Some(normalized);
        }
    }

    pub fn snapshot(&self) -> LanguageStateSnapshot {
        let applied_chat_language = self.applied_chat_language();
        let reply_target_language = self.reply_target_language();

        LanguageStateSnapshot {
            mode: self.mode.clone(),
            manual_language: self.manual_language.clone(),
            detected_chat_language: self.detected_chat_language.clone(),
            applied_chat_language,
            reply_target_language,
        }
    }

    fn applied_chat_language(&self) -> String {
        if self.mode == MODE_MANUAL {
            self.manual_language
                .clone()
                .unwrap_or_else(|| DEFAULT_CHAT_LANGUAGE.to_string())
        } else {
            DEFAULT_CHAT_LANGUAGE.to_string()
        }
    }

    fn reply_target_language(&self) -> String {
        if let Some(detected) = self.detected_chat_language.as_deref() {
            let normalized = detected.trim();
            if !normalized.is_empty() && normalized != "unknown" {
                return normalized.to_string();
            }
        }

        if self.mode == MODE_MANUAL {
            self.manual_language
                .clone()
                .unwrap_or_else(|| DEFAULT_REPLY_TARGET_LANGUAGE.to_string())
        } else {
            DEFAULT_REPLY_TARGET_LANGUAGE.to_string()
        }
    }
}
