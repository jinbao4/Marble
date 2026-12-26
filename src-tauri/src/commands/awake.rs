use std::{process::Child, sync::Mutex};

/// Keeps the display on while the full-screen view is playing.
#[derive(Default)]
pub struct Awake(Mutex<Option<Child>>);

impl Awake {
    fn set(&self, on: bool) -> std::io::Result<()> {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if on == held.is_some() {
            return Ok(());
        }
        if let Some(mut child) = held.take() {
            child.kill()?;
            child.wait()?;
        } else if cfg!(target_os = "macos") {
            // macOS's own tool. With -w it also stops if Marble quits or crashes.
            *held = Some(
                std::process::Command::new("/usr/bin/caffeinate")
                    .args(["-d", "-w", &std::process::id().to_string()])
                    .spawn()?,
            );
        }
        Ok(())
    }
}

#[tauri::command]
pub fn keep_awake(awake: tauri::State<'_, Awake>, on: bool) {
    // Without it the display just dims as usual, so a failure isn't worth a message.
    let _ = awake.set(on);
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::Awake;

    #[test]
    fn holds_one_helper_and_lets_it_go() {
        let awake = Awake::default();
        let helper = || awake.0.lock().unwrap().as_ref().map(|child| child.id());
        awake.set(true).unwrap();
        let first = helper();
        assert!(first.is_some());
        awake.set(true).unwrap();
        assert_eq!(helper(), first);
        awake.set(false).unwrap();
        assert_eq!(helper(), None);
        awake.set(false).unwrap();
    }
}
