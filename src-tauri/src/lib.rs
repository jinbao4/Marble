mod auth;
mod commands;
mod debug;
mod downloads;
mod error;
mod models;
mod music;
mod playback_limit;
mod playlist;
mod podcast_audio;
mod session;
mod spotify;
mod state;
mod unlocks;

use commands::{catalog, library, lyrics, media};
use tauri::Manager;

#[tauri::command]
fn login_start() -> bool {
    std::env::args_os().any(|arg| arg == "--login")
}

/// Marble's own fades and scrolling are part of how it looks, so they stay on even when
/// Windows' animation effects are off. Every window has to start with the same switches.
#[cfg(windows)]
fn keep_moving() {
    const NAME: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
    let mut switches = std::env::var(NAME).unwrap_or_default();
    switches.push_str(" --force-prefers-no-reduced-motion --enable-smooth-scrolling");
    // SAFETY: nothing else is running yet, so nothing can be reading the environment.
    unsafe { std::env::set_var(NAME, switches.trim_start()) };
}

pub fn run() {
    #[cfg(windows)]
    keep_moving();
    tauri::Builder::default()
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--login")
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("marble", music::cover)
        .on_window_event(commands::screen::window_event)
        .on_menu_event(commands::remote::menu_event)
        .setup(|app| {
            debug::init(app.handle());
            let cooldown = app.path().app_cache_dir().ok().and_then(|dir| {
                std::fs::create_dir_all(&dir).ok()?;
                Some(dir.join("playback-limit.json"))
            });
            let network = app.path().app_config_dir().ok().and_then(|dir| {
                std::fs::create_dir_all(&dir).ok()?;
                Some(dir.join("network.json"))
            });
            let state = state::AppState::new(cooldown, network);
            state.playback_limit.event(playback_limit::Event::Started);
            app.manage(state);
            app.manage(commands::awake::Awake::default());
            app.manage(commands::remote::MenuBar::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            login_start,
            commands::settings::proxy_settings,
            commands::updates::check_update,
            commands::updates::install_update,
            commands::updates::restart_app,
            commands::awake::keep_awake,
            commands::others::others_playing,
            commands::playlists::add_to_playlist,
            commands::playlists::remove_from_playlist,
            commands::playlists::move_in_playlist,
            commands::playlists::create_playlist,
            commands::playlists::rename_playlist,
            commands::settings::open_spotify_settings,
            commands::auth::sign_in,
            commands::auth::spotify_profile,
            commands::auth::open_spotify_account,
            commands::auth::sign_out,
            commands::auth::spotify_identity,
            commands::auth::spotify_playback_update,
            commands::auth::now_playing,
            commands::auth::auth_status,
            commands::connect::connect_update,
            commands::connect::connect_verify,
            unlocks::unlock_usage,
            media::resolve_media,
            media::fairplay_certificate,
            media::fairplay_license,
            media::widevine_certificate,
            media::widevine_license,
            lyrics::get_lyrics,
            catalog::search,
            catalog::songs,
            commands::artists::artist,
            commands::artists::album,
            commands::artists::new_releases,
            library::playlist_tracks,
            commands::liked::set_track_liked,
            commands::podcasts::search_podcasts,
            commands::podcasts::podcast,
            commands::podcasts::podcast_episodes,
            commands::podcasts::open_episode,
            podcast_audio::resolve_episode,
            downloads::download_episode,
            downloads::downloads,
            downloads::remove_download,
            music::music,
            music::choose_music,
            music::forget_music,
            music::music_song,
            library::library,
            library::recently_played,
            library::daily_mixes,
            commands::screen::lyrics_screen,
            commands::screen::window_shown,
            commands::remote::menu_bar,
            commands::remote::set_shortcuts,
            commands::discover::radio,
            commands::discover::credits,
            commands::discover::following,
            commands::discover::set_following,
            commands::discover::cover_video,
            commands::discover::previews,
            commands::discover::genres,
            commands::discover::genre,
            commands::discover::devices,
            commands::discover::play_on,
        ])
        .build(tauri::generate_context!())
        .expect("unable to start Marble")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { code, api, .. } = event {
                let state = app.state::<state::AppState>();
                if code == Some(tauri::RESTART_EXIT_CODE) || state.connect.is_quitting() {
                    return;
                }
                api.prevent_exit();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<state::AppState>();
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_secs(2),
                        state.connect.shutdown(true),
                    )
                    .await;
                    app.exit(code.unwrap_or(0));
                });
            }
        });
}
