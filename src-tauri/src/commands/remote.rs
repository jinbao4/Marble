//! Controls outside Marble's own window: the menu bar icon and shortcuts that work in every app.
use std::{collections::HashMap, sync::Mutex};

use tauri::{
    AppHandle, Emitter, Manager, State, Wry,
    menu::{Menu, MenuBuilder, MenuEvent, MenuItem, MenuItemBuilder},
    tray::TrayIconBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::error::{Error, Result};

const ICON: &str = "marble";
const ACTIONS: [&str; 4] = ["toggle", "next", "previous", "show"];

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Other(error.to_string())
}

fn act(app: &AppHandle, action: &str) {
    if action != "show" {
        let _ = app.emit_to("main", "remote", action);
    } else if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The menu's own rows. They change in place, because a new menu would close one that's open.
pub struct Rows {
    song: MenuItem<Wry>,
    toggle: MenuItem<Wry>,
    next: MenuItem<Wry>,
    previous: MenuItem<Wry>,
}

/// Set while the icon is showing.
#[derive(Default)]
pub struct MenuBar(Mutex<Option<Rows>>);

impl Rows {
    fn new(app: &AppHandle) -> tauri::Result<(Self, Menu<Wry>)> {
        let item = |id: &str, text: &str| MenuItemBuilder::with_id(id, text).build(app);
        let rows = Self {
            song: MenuItemBuilder::with_id("song", "")
                .enabled(false)
                .build(app)?,
            toggle: item("toggle", "Play")?,
            next: item("next", "Next song")?,
            previous: item("previous", "Previous song")?,
        };
        let menu = MenuBuilder::new(app)
            .item(&rows.song)
            .separator()
            .items(&[&rows.toggle, &rows.next, &rows.previous])
            .separator()
            .item(&item("show", "Show Marble")?)
            .quit()
            .build()?;
        Ok((rows, menu))
    }

    fn show(&self, song: Option<&str>, playing: bool) -> tauri::Result<()> {
        self.song.set_text(menu_text(song))?;
        self.toggle
            .set_text(if playing { "Pause" } else { "Play" })?;
        for row in [&self.toggle, &self.next, &self.previous] {
            row.set_enabled(song.is_some())?;
        }
        Ok(())
    }
}

fn menu_text(song: Option<&str>) -> String {
    let name = match song {
        // A menu as wide as the longest title looks broken.
        Some(song) if song.chars().count() > 48 => {
            format!("{}…", song.chars().take(47).collect::<String>())
        }
        Some(song) => song.to_owned(),
        None => "Nothing playing".into(),
    };
    // A single & marks a shortcut letter in menus.
    name.replace('&', "&&")
}

/// Registered once for the whole app. Tauri would keep a second one each time the icon came back.
pub fn menu_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    if ACTIONS.contains(&id) {
        act(app, id);
    }
}

#[tauri::command]
pub fn menu_bar(
    app: AppHandle,
    bar: State<'_, MenuBar>,
    on: bool,
    song: Option<String>,
    playing: bool,
) -> Result<()> {
    let mut shown = bar.0.lock().map_err(failed)?;
    if !on {
        *shown = None;
        app.remove_tray_by_id(ICON);
        return Ok(());
    }
    if let Some(rows) = shown.as_ref() {
        return rows.show(song.as_deref(), playing).map_err(failed);
    }
    let (rows, menu) = Rows::new(&app).map_err(failed)?;
    rows.show(song.as_deref(), playing).map_err(failed)?;
    let builder = TrayIconBuilder::with_id(ICON).tooltip("Marble").menu(&menu);
    // macOS colours a plain black picture to suit the menu bar. Elsewhere the app's icon is clearer.
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(tauri::include_image!("icons/menu-bar.png"));
    #[cfg(not(target_os = "macos"))]
    let builder = match app.default_window_icon() {
        Some(icon) => builder.icon(icon.clone()),
        None => builder,
    };
    builder.build(&app).map_err(failed)?;
    *shown = Some(rows);
    Ok(())
}

/// Replaces every shortcut. Returns the actions whose keys couldn't be used.
#[tauri::command]
pub fn set_shortcuts(app: AppHandle, keys: HashMap<String, String>) -> Result<Vec<String>> {
    let shortcuts = app.global_shortcut();
    shortcuts.unregister_all().map_err(failed)?;
    let mut taken = Vec::new();
    for (action, keys) in keys {
        if !ACTIONS.contains(&action.as_str()) {
            return Err(Error::InvalidInput("unknown shortcut"));
        }
        let run = action.clone();
        let set = keys.parse::<Shortcut>().is_ok_and(|shortcut| {
            shortcuts
                .on_shortcut(shortcut, move |app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        act(app, &run);
                    }
                })
                .is_ok()
        });
        if !set {
            taken.push(action);
        }
    }
    Ok(taken)
}

#[cfg(test)]
mod tests {
    use tauri_plugin_global_shortcut::Shortcut;

    #[test]
    fn keeps_menu_titles_short_and_whole() {
        assert_eq!(super::menu_text(None), "Nothing playing");
        assert_eq!(super::menu_text(Some("Up & Down")), "Up && Down");
        let long = super::menu_text(Some(&"é".repeat(60)));
        assert_eq!((long.chars().count(), long.ends_with('…')), (48, true));
    }

    #[test]
    fn reads_the_keys_the_settings_page_sends() {
        for keys in [
            "alt+super+KeyP",
            "control+alt+shift+super+ArrowRight",
            "control+Digit1",
            "alt+Space",
            "super+Comma",
            "control+BracketLeft",
            "alt+Backquote",
            "F8",
        ] {
            assert!(keys.parse::<Shortcut>().is_ok(), "{keys}");
        }
    }
}
