use crate::language::SharedLanguageState;
use crate::openai::{extract_chat_messages, ChatExtractedEvent};
use anyhow::{Context, Result};
use image::{imageops::crop_imm, RgbaImage};
use reqwest::Client;
use tauri::{AppHandle, Manager};
use xcap::Monitor;

#[derive(Debug, Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

pub async fn capture_and_emit_once(
    app_handle: &AppHandle,
    language_state: &SharedLanguageState,
    openai_api_key: &str,
) -> Result<()> {
    let client = Client::new();
    let target_rect = get_scanner_rect(app_handle)?;
    let current_frame = capture_scanner_region(target_rect)?;
    let snapshot = language_state
        .lock()
        .map_err(|_| anyhow::anyhow!("Falha ao acessar estado de idioma"))?
        .snapshot();

    let extraction_output = extract_chat_messages(
        &client,
        &current_frame,
        &snapshot.applied_chat_language,
        openai_api_key,
    )
    .await?;

    app_handle
        .emit_all("openai_response", extraction_output.trace.clone())
        .context("Falha ao emitir evento openai_response (ocr)")?;

    {
        let mut state_guard = language_state
            .lock()
            .map_err(|_| anyhow::anyhow!("Falha ao atualizar idioma detectado"))?;
        state_guard.update_detected_chat_language(&extraction_output.parsed.detected_chat_language);
    }

    let updated_snapshot = language_state
        .lock()
        .map_err(|_| anyhow::anyhow!("Falha ao ler estado de idioma atualizado"))?
        .snapshot();

    let payload = ChatExtractedEvent {
        items: extraction_output.parsed.items,
        detected_chat_language: extraction_output.parsed.detected_chat_language,
        applied_chat_language: snapshot.applied_chat_language,
        reply_target_language: updated_snapshot.reply_target_language,
        language_mode: snapshot.mode,
    };

    app_handle
        .emit_all("chat_extracted", payload)
        .context("Falha ao emitir evento chat_extracted")?;

    Ok(())
}

fn get_scanner_rect(app_handle: &AppHandle) -> Result<Rect> {
    let window = app_handle
        .get_window("scanner_window")
        .context("scanner_window nao encontrada")?;

    let position = window
        .outer_position()
        .context("Falha ao obter posicao da scanner_window")?;
    let size = window
        .outer_size()
        .context("Falha ao obter tamanho da scanner_window")?;

    Ok(Rect {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

fn capture_scanner_region(target: Rect) -> Result<RgbaImage> {
    let monitors = Monitor::all().context("Falha ao listar monitores via xcap")?;

    let monitor = monitors
        .into_iter()
        .find(|m| is_rect_inside_monitor(target, m).unwrap_or(false))
        .context("Nenhum monitor contem totalmente a scanner_window")?;

    let monitor_x = monitor.x().context("Falha ao ler x do monitor")?;
    let monitor_y = monitor.y().context("Falha ao ler y do monitor")?;

    let full_image = monitor
        .capture_image()
        .context("Falha na captura do monitor com xcap")?;

    let rel_x = (target.x - monitor_x).max(0) as u32;
    let rel_y = (target.y - monitor_y).max(0) as u32;
    let max_w = full_image.width().saturating_sub(rel_x);
    let max_h = full_image.height().saturating_sub(rel_y);

    let crop_w = target.width.min(max_w);
    let crop_h = target.height.min(max_h);

    if crop_w == 0 || crop_h == 0 {
        anyhow::bail!("Regiao de captura invalida (largura/altura zero)");
    }

    Ok(crop_imm(&full_image, rel_x, rel_y, crop_w, crop_h).to_image())
}

fn is_rect_inside_monitor(target: Rect, monitor: &Monitor) -> Result<bool> {
    let mx = monitor.x().context("Falha ao ler monitor.x")?;
    let my = monitor.y().context("Falha ao ler monitor.y")?;
    let mw = monitor.width().context("Falha ao ler monitor.width")?;
    let mh = monitor.height().context("Falha ao ler monitor.height")?;

    let target_right = target.x.saturating_add(target.width as i32);
    let target_bottom = target.y.saturating_add(target.height as i32);
    let monitor_right = mx.saturating_add(mw as i32);
    let monitor_bottom = my.saturating_add(mh as i32);

    Ok(target.x >= mx
        && target.y >= my
        && target_right <= monitor_right
        && target_bottom <= monitor_bottom)
}
