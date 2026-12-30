fn main() {
    // Releases only raise the version in package.json, not the one in Cargo.toml.
    println!("cargo:rerun-if-changed=../package.json");
    let package = std::fs::read_to_string("../package.json").expect("package.json is missing");
    let package: serde_json::Value = serde_json::from_str(&package).expect("invalid package.json");
    let version = package["version"]
        .as_str()
        .expect("package.json has no version");
    println!("cargo:rustc-env=MARBLE_VERSION={version}");

    // Every command is listed here, in lib.rs, and as `allow-<name>` in
    // capabilities/default.json. Miss one and the call is rejected.
    let commands = &[
        "login_start",
        "proxy_settings",
        "check_update",
        "install_update",
        "restart_app",
        "keep_awake",
        "others_playing",
        "add_to_playlist",
        "remove_from_playlist",
        "move_in_playlist",
        "create_playlist",
        "rename_playlist",
        "open_spotify_settings",
        "sign_in",
        "spotify_profile",
        "open_spotify_account",
        "sign_out",
        "spotify_identity",
        "spotify_playback_update",
        "now_playing",
        "auth_status",
        "connect_update",
        "connect_verify",
        "unlock_usage",
        "resolve_media",
        "fairplay_certificate",
        "fairplay_license",
        "widevine_certificate",
        "widevine_license",
        "get_lyrics",
        "search",
        "new_releases",
        "artist",
        "album",
        "playlist_tracks",
        "set_track_liked",
        "search_podcasts",
        "podcast",
        "podcast_episodes",
        "open_episode",
        "resolve_episode",
        "download_episode",
        "downloads",
        "remove_download",
        "music",
        "choose_music",
        "forget_music",
        "music_song",
        "library",
        "recently_played",
        "daily_mixes",
        "lyrics_screen",
        "window_shown",
        "menu_bar",
        "set_shortcuts",
        "radio",
        "credits",
        "following",
        "set_following",
        "cover_video",
        "previews",
        "genres",
        "genre",
        "devices",
        "play_on",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("tauri build script failed");
}
