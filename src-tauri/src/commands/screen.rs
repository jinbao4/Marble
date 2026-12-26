//! The lyrics window. It only shows what the main window plays.
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent,
};

use crate::error::{Error, Result};

const LYRICS: &str = "lyrics";

fn failed(error: tauri::Error) -> Error {
    Error::Other(format!("Marble couldn’t open the lyrics window: {error}"))
}

#[tauri::command(async)]
pub fn lyrics_screen(app: AppHandle, window: WebviewWindow, on: bool) -> Result<()> {
    if window.label() != "main" {
        return Err(Error::InvalidInput(
            "the lyrics window opens from the main window",
        ));
    }
    if let Some(open) = app.get_webview_window(LYRICS) {
        return if on {
            open.set_focus().map_err(failed)
        } else {
            open.close().map_err(failed)
        };
    }
    if !on {
        return Ok(());
    }
    let mut builder = WebviewWindowBuilder::new(&app, LYRICS, WebviewUrl::App("screen".into()))
        .title("Marble lyrics")
        .inner_size(960.0, 600.0)
        .min_inner_size(480.0, 320.0)
        .background_color(tauri::window::Color(18, 18, 18, 255));
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true);
    }
    let here = window.current_monitor().map_err(failed)?;
    let other = window
        .available_monitors()
        .map_err(failed)?
        .into_iter()
        .find(|monitor| {
            here.as_ref()
                .is_some_and(|here| here.position() != monitor.position())
        });
    if let Some(monitor) = &other {
        let corner = monitor.position().to_logical::<f64>(monitor.scale_factor());
        builder = builder.position(corner.x + 60.0, corner.y + 60.0);
    }
    let lyrics = builder.build().map_err(failed)?;
    if other.is_some() {
        // It fills the display it's on, so it has to be there first.
        lyrics.set_fullscreen(true).map_err(failed)?;
    }
    Ok(())
}

/// Tells the main window when the lyrics close, and closes them along with it.
pub fn window_event(window: &Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Destroyed) {
        return;
    }
    let app = window.app_handle();
    match window.label() {
        LYRICS => {
            let _ = app.emit_to("main", "lyrics-screen-closed", ());
        }
        "main" => {
            if let Some(lyrics) = app.get_webview_window(LYRICS) {
                let _ = lyrics.close();
            }
        }
        _ => {}
    }
}
