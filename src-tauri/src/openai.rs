use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use image::{DynamicImage, ImageFormat, RgbaImage};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Cursor;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageItem {
    pub contact: String,
    pub message: String,
    pub side: String,
    #[serde(default)]
    pub datetime: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatObservationItem {
    pub obs: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChatItem {
    Observation(ChatObservationItem),
    Message(ChatMessageItem),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationOutput {
    pub translated_text: String,
    pub back_translation: String,
    pub target_language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatExtractionResult {
    pub detected_chat_language: String,
    pub items: Vec<ChatItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatExtractedEvent {
    pub items: Vec<ChatItem>,
    pub detected_chat_language: String,
    pub applied_chat_language: String,
    pub reply_target_language: String,
    pub language_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAiResponseTrace {
    pub operation: String,
    pub raw_response_json: String,
    pub raw_content: String,
}

#[derive(Debug, Clone)]
pub struct ExtractChatOutput {
    pub parsed: ChatExtractionResult,
    pub trace: OpenAiResponseTrace,
}

#[derive(Debug, Clone)]
pub struct TranslateTextOutput {
    pub parsed: TranslationOutput,
    pub trace: OpenAiResponseTrace,
}

#[derive(Debug, Clone, Deserialize)]
struct TranslationModelOutput {
    translated_text: String,
    back_translation: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ChatExtractionRaw {
    detected_chat_language: Option<String>,
    #[serde(default)]
    items: Vec<ChatItem>,
    #[serde(default)]
    messages: Vec<ChatMessageItem>,
}

fn strip_markdown_fence(content: &str) -> String {
    let trimmed = content.trim();
    if !trimmed.starts_with("```") {
        return trimmed.to_string();
    }

    let mut lines: Vec<&str> = trimmed.lines().collect();
    if !lines.is_empty() && lines[0].trim_start().starts_with("```") {
        lines.remove(0);
    }
    if !lines.is_empty() && lines[lines.len() - 1].trim().starts_with("```") {
        lines.pop();
    }

    lines.join("\n").trim().to_string()
}

fn extract_json_substring(content: &str) -> Option<String> {
    let object_start = content.find('{');
    let array_start = content.find('[');

    let start = match (object_start, array_start) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };

    let object_end = content.rfind('}');
    let array_end = content.rfind(']');
    let end = match (object_end, array_end) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };

    if end < start {
        return None;
    }

    Some(content[start..=end].trim().to_string())
}

fn parse_model_json<T: DeserializeOwned>(content: &str, context: &str) -> Result<T> {
    let raw = content.trim().to_string();
    let without_fence = strip_markdown_fence(&raw);
    let extracted_from_raw = extract_json_substring(&raw);
    let extracted_from_fence = extract_json_substring(&without_fence);

    let mut attempts = vec![raw.clone(), without_fence.clone()];
    if let Some(candidate) = extracted_from_raw {
        attempts.push(candidate);
    }
    if let Some(candidate) = extracted_from_fence {
        attempts.push(candidate);
    }

    let mut last_error = String::new();
    for candidate in attempts {
        if candidate.is_empty() {
            continue;
        }

        match serde_json::from_str::<T>(&candidate) {
            Ok(parsed) => return Ok(parsed),
            Err(err) => last_error = err.to_string(),
        }
    }

    Err(anyhow!("{context}. Erro de parse: {last_error}"))
}

fn normalize_chat_items(items: Vec<ChatItem>) -> Vec<ChatItem> {
    items
        .into_iter()
        .filter_map(|item| match item {
            ChatItem::Observation(obs) => {
                let normalized_obs = obs.obs.trim().to_string();
                if normalized_obs.is_empty() {
                    None
                } else {
                    Some(ChatItem::Observation(ChatObservationItem { obs: normalized_obs }))
                }
            }
            ChatItem::Message(mut msg) => {
                msg.contact = msg.contact.trim().to_string();
                msg.message = msg.message.trim().to_string();
                msg.side = msg.side.trim().to_lowercase();
                msg.color = msg.color.trim().to_lowercase();
                msg.datetime = msg.datetime.trim().to_string();

                if msg.contact.is_empty() || msg.message.is_empty() {
                    None
                } else {
                    Some(ChatItem::Message(msg))
                }
            }
        })
        .collect()
}

fn parse_chat_extraction_content(content: &str) -> Result<ChatExtractionResult> {
    let parsed = match parse_model_json::<ChatExtractionRaw>(
        content,
        "A OpenAI nao retornou JSON de extracao no formato esperado",
    ) {
        Ok(raw) => {
            let mut items = if raw.items.is_empty() && !raw.messages.is_empty() {
                raw.messages.into_iter().map(ChatItem::Message).collect()
            } else {
                raw.items
            };
            items = normalize_chat_items(items);

            ChatExtractionResult {
                detected_chat_language: raw
                    .detected_chat_language
                    .unwrap_or_else(|| "unknown".to_string()),
                items,
            }
        }
        Err(_) => {
            // Fallback para quando o modelo retornar apenas array misto.
            let items = parse_model_json::<Vec<ChatItem>>(
                content,
                "A OpenAI nao retornou array de itens no formato esperado",
            )?;
            ChatExtractionResult {
                detected_chat_language: "unknown".to_string(),
                items: normalize_chat_items(items),
            }
        }
    };

    Ok(parsed)
}

fn parse_hhmm(datetime: &str) -> Option<u16> {
    let value = datetime.trim();
    if value.len() != 5 || !value.contains(':') {
        return None;
    }

    let mut parts = value.split(':');
    let hour = parts.next()?.parse::<u16>().ok()?;
    let minute = parts.next()?.parse::<u16>().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(hour * 60 + minute)
}

fn has_suspicious_grouping(items: &[ChatItem]) -> bool {
    let mut sides: Vec<&str> = Vec::new();
    let mut times: Vec<u16> = Vec::new();

    for item in items {
        if let ChatItem::Message(message) = item {
            let side = message.side.as_str();
            if side == "left" || side == "right" {
                sides.push(side);
            }
            if let Some(value) = parse_hhmm(&message.datetime) {
                times.push(value);
            }
        }
    }

    if sides.len() < 4 {
        return false;
    }

    let has_left = sides.iter().any(|side| *side == "left");
    let has_right = sides.iter().any(|side| *side == "right");
    if !(has_left && has_right) {
        return false;
    }

    let transitions = sides
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .count();
    let grouped_by_side = transitions <= 1;

    let has_time_inversion = times
        .windows(2)
        .any(|pair| pair[1] < pair[0]);

    grouped_by_side || has_time_inversion
}

fn enforce_datetime_order_if_needed(items: Vec<ChatItem>) -> Vec<ChatItem> {
    if items.len() < 3 {
        return items;
    }

    let mut parsed_times_in_original_order: Vec<u16> = Vec::new();
    for item in &items {
        if let ChatItem::Message(message) = item {
            if let Some(minutes) = parse_hhmm(&message.datetime) {
                parsed_times_in_original_order.push(minutes);
            }
        }
    }

    if parsed_times_in_original_order.len() < 3 {
        return items;
    }

    let has_inversion = parsed_times_in_original_order
        .windows(2)
        .any(|pair| pair[1] < pair[0]);
    if !has_inversion {
        return items;
    }

    #[derive(Clone)]
    struct IndexedItem {
        item: ChatItem,
        original_index: usize,
        parsed_time: Option<u16>,
        next_message_time: Option<u16>,
    }

    let mut indexed: Vec<IndexedItem> = Vec::with_capacity(items.len());
    for (index, item) in items.into_iter().enumerate() {
        let parsed_time = match &item {
            ChatItem::Message(message) => parse_hhmm(&message.datetime),
            ChatItem::Observation(_) => None,
        };
        indexed.push(IndexedItem {
            item,
            original_index: index,
            parsed_time,
            next_message_time: None,
        });
    }

    // Para observações, usa o próximo horário de mensagem como âncora para manter
    // separadores (ex.: "Hoje") próximos ao bloco certo após ordenação temporal.
    for i in 0..indexed.len() {
        if matches!(indexed[i].item, ChatItem::Observation(_)) {
            let mut anchor: Option<u16> = None;
            for next in (i + 1)..indexed.len() {
                if let Some(minutes) = indexed[next].parsed_time {
                    anchor = Some(minutes);
                    break;
                }
            }
            if anchor.is_none() {
                for prev in (0..i).rev() {
                    if let Some(minutes) = indexed[prev].parsed_time {
                        anchor = Some(minutes);
                        break;
                    }
                }
            }
            indexed[i].next_message_time = anchor;
        }
    }

    indexed.sort_by_key(|entry| match &entry.item {
        ChatItem::Observation(_) => (
            entry.next_message_time.unwrap_or(u16::MAX),
            0_u8,
            entry.original_index,
        ),
        ChatItem::Message(_) => (
            entry.parsed_time.unwrap_or(u16::MAX),
            1_u8,
            entry.original_index,
        ),
    });

    indexed.into_iter().map(|entry| entry.item).collect()
}

async fn reorder_chat_items_if_needed(
    client: &Client,
    api_key: &str,
    parsed: &ChatExtractionResult,
) -> Result<ChatExtractionResult> {
    if !has_suspicious_grouping(&parsed.items) {
        return Ok(parsed.clone());
    }

    let reorder_prompt = r#"Você é um normalizador de ordem de mensagens de chat.
Receberá um JSON de itens já extraídos de um screenshot.
Sua tarefa é REORDENAR SOMENTE o array `items` para refletir a ordem visual de leitura de cima para baixo.
REGRAS:
1) Não alterar nenhum texto de campo (`obs`, `contact`, `message`, `side`, `datetime`, `color`).
2) Não remover nem adicionar itens.
3) Não agrupar mensagens por usuário.
4) Preserve observações `obs` na posição coerente com a sequência temporal/visual.
5) Retorne apenas JSON válido no mesmo formato:
{
  "detected_chat_language": "...",
  "items": [...]
}"#;

    let payload = json!({
        "model": "gpt-5.4-mini",
        "temperature": 0.0,
        "messages": [
            { "role": "system", "content": reorder_prompt },
            {
                "role": "user",
                "content": format!(
                    "Reordene estes itens sem alterar conteúdo:\n{}",
                    serde_json::to_string_pretty(parsed).unwrap_or_else(|_| "{}".to_string())
                )
            }
        ]
    });

    let response_json: Value = client
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(&api_key)
        .json(&payload)
        .send()
        .await
        .context("Falha de rede ao chamar OpenAI para reordenacao")?
        .error_for_status()
        .context("OpenAI retornou erro na reordenacao")?
        .json()
        .await
        .context("Falha ao ler resposta JSON da reordenacao")?;

    let content = response_json
        .get("choices")
        .and_then(|v| v.get(0))
        .and_then(|v| v.get("message"))
        .and_then(|v| v.get("content"))
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Resposta da OpenAI sem content de texto na reordenacao"))?;

    let raw_response_json = serde_json::to_string_pretty(&response_json)
        .unwrap_or_else(|_| response_json.to_string());
    println!("[openai][ocr-reorder] raw_response_json:\n{raw_response_json}");
    println!("[openai][ocr-reorder] raw_content:\n{content}");

    let reordered = parse_chat_extraction_content(content)?;
    Ok(ChatExtractionResult {
        detected_chat_language: reordered.detected_chat_language,
        items: enforce_datetime_order_if_needed(reordered.items),
    })
}

pub async fn extract_chat_messages(
    client: &Client,
    frame: &RgbaImage,
    output_language: &str,
    openai_api_key: &str,
) -> Result<ExtractChatOutput> {
    let mut png_bytes = Vec::new();
    DynamicImage::ImageRgba8(frame.clone())
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .context("Falha ao converter frame para PNG")?;

    let b64 = STANDARD.encode(png_bytes);
    let data_url = format!("data:image/png;base64,{b64}");

    let system_prompt = format!(
        r#"Você é um extrator OCR para chats.
Retorne SOMENTE um JSON válido no formato:
{{
  "detected_chat_language": "codigo-idioma",
  "items": [
    {{
      "obs": "Texto centralizado de separador/aviso da plataforma"
    }},
    {{
      "contact": "Nome",
      "message": "Texto traduzido para idioma alvo",
      "side": "left|right",
      "datetime": "11:30 ou 13/ago (se existir)",
      "color": "blue|pink|yellow|green|purple|..."
    }}
  ]
}}
Sem markdown, sem texto adicional, sem explicações.
Se não houver conteúdo legível, retorne: {{"detected_chat_language":"unknown","items":[]}}
REGRAS OBRIGATORIAS:
1) Preserve a ordem EXATA de leitura do chat de cima para baixo.
2) NUNCA agrupe mensagens do mesmo usuário.
3) Inclua observações centralizadas (dia, "Hoje", avisos da plataforma) como {{ "obs": "..." }}.
4) Em mensagens, preencha datetime exatamente como aparece na tela; se não houver, use "".
5) Identifique contato por contexto visual quando nome não aparece no balão:
   - Exemplo WhatsApp: cabeçalho com contato, lado esquerdo = contato, lado direito = usuário local.
6) Traduza SEMPRE o campo message para o idioma alvo: {}.
7) Use detected_chat_language no idioma original do chat (ex.: pt-BR, en, es, fr, de)."#,
        output_language
    );

    let payload = json!({
        "model": "gpt-5.4-mini",
        "temperature": 0.0,
        "messages": [
            { "role": "system", "content": system_prompt },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": "Extraia as mensagens deste chat." },
                    { "type": "image_url", "image_url": { "url": data_url } }
                ]
            }
        ]
    });

    let response_json: Value = client
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(openai_api_key)
        .json(&payload)
        .send()
        .await
        .context("Falha de rede ao chamar OpenAI Vision")?
        .error_for_status()
        .context("OpenAI retornou status de erro")?
        .json()
        .await
        .context("Falha ao decodificar resposta JSON da OpenAI")?;

    let content = response_json
        .get("choices")
        .and_then(|v| v.get(0))
        .and_then(|v| v.get("message"))
        .and_then(|v| v.get("content"))
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Resposta da OpenAI sem content de texto"))?;

    let raw_response_json = serde_json::to_string_pretty(&response_json)
        .unwrap_or_else(|_| response_json.to_string());
    println!("[openai][ocr] raw_response_json:\n{raw_response_json}");
    println!("[openai][ocr] raw_content:\n{content}");

    let mut parsed = parse_chat_extraction_content(content)?;
    parsed.items = enforce_datetime_order_if_needed(parsed.items);
    parsed = reorder_chat_items_if_needed(client, openai_api_key, &parsed).await?;
    parsed.items = enforce_datetime_order_if_needed(parsed.items);

    Ok(ExtractChatOutput {
        parsed,
        trace: OpenAiResponseTrace {
            operation: "ocr_chat_extraction".to_string(),
            raw_response_json,
            raw_content: content.to_string(),
        },
    })
}

pub async fn translate_user_text(
    client: &Client,
    text: &str,
    target_language: &str,
    openai_api_key: &str,
) -> Result<TranslateTextOutput> {
    let payload = json!({
        "model": "gpt-5.4-mini",
        "temperature": 0.0,
        "messages": [
            {
                "role": "system",
                "content": format!(
                    "Você traduz mensagens de chat. Detecte automaticamente o idioma do texto do usuário. \
Responda estritamente em JSON: {{\"translated_text\":\"...\",\"back_translation\":\"...\"}}. \
translated_text deve estar no idioma alvo {}. \
back_translation deve voltar para o MESMO idioma original do texto do usuário.",
                    target_language
                )
            },
            {
                "role": "user",
                "content": format!("Texto para traduzir: {text}")
            }
        ]
    });

    let response_json: Value = client
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(openai_api_key)
        .json(&payload)
        .send()
        .await
        .context("Falha de rede ao chamar OpenAI para traducao")?
        .error_for_status()
        .context("OpenAI retornou erro na traducao")?
        .json()
        .await
        .context("Falha ao ler JSON da traducao")?;

    let content = response_json
        .get("choices")
        .and_then(|v| v.get(0))
        .and_then(|v| v.get("message"))
        .and_then(|v| v.get("content"))
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Resposta de traducao sem content de texto"))?;

    let raw_response_json = serde_json::to_string_pretty(&response_json)
        .unwrap_or_else(|_| response_json.to_string());
    println!("[openai][translate] raw_response_json:\n{raw_response_json}");
    println!("[openai][translate] raw_content:\n{content}");

    let parsed: TranslationModelOutput =
        parse_model_json(content, "Formato invalido da traducao retornada")?;

    Ok(TranslateTextOutput {
        parsed: TranslationOutput {
        translated_text: parsed.translated_text,
        back_translation: parsed.back_translation,
        target_language: target_language.to_string(),
        },
        trace: OpenAiResponseTrace {
            operation: "text_translation".to_string(),
            raw_response_json,
            raw_content: content.to_string(),
        },
    })
}
