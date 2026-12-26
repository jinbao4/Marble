//! Updates from Marble's GitHub releases. The address and the public key that every
//! update must be signed for are in tauri.conf.json.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use tauri::AppHandle;
use tauri_plugin_updater::{Error as UpdateError, Update, UpdaterExt};

use crate::error::{Error, Result};

static INSTALLING: AtomicBool = AtomicBool::new(false);

#[derive(serde::Serialize)]
pub struct NewVersion {
    version: String,
    notes: String,
}

/// The newer version on GitHub, if there is one.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<NewVersion>> {
    Ok(find(&app).await?.map(|update| NewVersion {
        notes: update.body.clone().unwrap_or_default(),
        version: update.version,
    }))
}

/// Downloads the newer version, checks its signature and swaps the app for it.
/// The old version keeps running until Marble restarts.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<()> {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return Err(Error::InvalidInput("An update is already on its way."));
    }
    let result = install(&app).await;
    INSTALLING.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.request_restart();
}

async fn install(app: &AppHandle) -> Result<()> {
    let update = find(app)
        .await?
        .ok_or(Error::InvalidInput("You already have the newest version."))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(explain)?;
    crate::debug::log(&format!("Update installed: {}", update.version));
    Ok(())
}

async fn find(app: &AppHandle) -> Result<Option<Update>> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(explain)?;
    match updater.check().await {
        // Nothing has been published yet, or not for this kind of computer.
        Err(
            UpdateError::ReleaseNotFound
            | UpdateError::TargetNotFound(_)
            | UpdateError::TargetsNotFound(_),
        ) => Ok(None),
        found => found.map_err(explain),
    }
}

fn explain(error: UpdateError) -> Error {
    match error {
        UpdateError::Reqwest(_) | UpdateError::Network(_) => {
            Error::Network("Marble couldn’t reach GitHub to update.".into())
        }
        UpdateError::Minisign(_) | UpdateError::Base64(_) | UpdateError::SignatureUtf8(_) => {
            Error::Other("This update isn’t signed by Marble, so it wasn’t installed.".into())
        }
        other => Error::Other(format!("The update didn’t work. {other}")),
    }
}
