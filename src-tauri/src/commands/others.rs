//! Which other apps are making sound, so Marble can step aside for a video. It only learns that
//! an app is playing something, never what, and needs no permission from the listener.

/// One number per app that's making sound. Marble and apps in a call are left out.
#[tauri::command]
pub fn others_playing() -> Vec<i32> {
    #[cfg(target_os = "macos")]
    return apps(&mac::sounds(), std::process::id() as i32);
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy)]
struct Sound {
    /// The app it belongs to. Browsers play sound from a helper process.
    app: i32,
    playing: bool,
    /// It has the microphone, so this is a call or dictation.
    listening: bool,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn apps(sounds: &[Sound], own: i32) -> Vec<i32> {
    let mut found: Vec<_> = sounds
        .iter()
        .filter(|sound| sound.playing && sound.app != own)
        .filter(|sound| !sounds.iter().any(|s| s.app == sound.app && s.listening))
        .map(|sound| sound.app)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

#[cfg(target_os = "macos")]
mod mac {
    use super::Sound;
    use std::ffi::c_void;

    // From CoreAudio's AudioHardware.h. Before macOS 14.2 there's no list, so nothing is found.
    #[repr(C)]
    struct Address {
        selector: u32,
        scope: u32,
        element: u32,
    }
    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        fn AudioObjectGetPropertyDataSize(
            object: u32,
            address: *const Address,
            qualifier_size: u32,
            qualifier: *const c_void,
            size: *mut u32,
        ) -> i32;
        fn AudioObjectGetPropertyData(
            object: u32,
            address: *const Address,
            qualifier_size: u32,
            qualifier: *const c_void,
            size: *mut u32,
            data: *mut c_void,
        ) -> i32;
    }
    unsafe extern "C" {
        fn responsibility_get_pid_responsible_for_pid(pid: i32) -> i32;
    }

    const SYSTEM: u32 = 1;

    fn address(selector: &[u8; 4]) -> Address {
        Address {
            selector: u32::from_be_bytes(*selector),
            scope: u32::from_be_bytes(*b"glob"),
            element: 0,
        }
    }

    fn number(object: u32, selector: &[u8; 4]) -> Option<u32> {
        let mut value = 0u32;
        let mut size = 4;
        // SAFETY: each of these properties is one 32-bit number, and `size` says so.
        let status = unsafe {
            AudioObjectGetPropertyData(
                object,
                &address(selector),
                0,
                std::ptr::null(),
                &mut size,
                (&raw mut value).cast(),
            )
        };
        (status == 0 && size == 4).then_some(value)
    }

    fn processes() -> Vec<u32> {
        let list = address(b"prs#");
        let mut size = 0;
        // SAFETY: only writes the size of the list.
        let status = unsafe {
            AudioObjectGetPropertyDataSize(SYSTEM, &list, 0, std::ptr::null(), &mut size)
        };
        if status != 0 {
            return Vec::new();
        }
        let mut objects = vec![0u32; size as usize / 4];
        // SAFETY: `objects` holds `size` bytes, and CoreAudio writes no more than that.
        let status = unsafe {
            AudioObjectGetPropertyData(
                SYSTEM,
                &list,
                0,
                std::ptr::null(),
                &mut size,
                objects.as_mut_ptr().cast(),
            )
        };
        // A process may have quit in between.
        objects.truncate(if status == 0 { size as usize / 4 } else { 0 });
        objects
    }

    pub fn sounds() -> Vec<Sound> {
        processes()
            .into_iter()
            .filter_map(|object| {
                let on = |selector| number(object, selector).is_some_and(|value| value != 0);
                let (playing, listening) = (on(b"piro"), on(b"piri"));
                if !playing && !listening {
                    return None;
                }
                let pid = number(object, b"ppid")? as i32;
                // SAFETY: takes any process ID, and answers with a negative one if it's gone.
                let app = unsafe { responsibility_get_pid_responsible_for_pid(pid) };
                Some(Sound {
                    app: if app > 0 { app } else { pid },
                    playing,
                    listening,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_app_once_without_marble_or_calls() {
        let sound = |app, playing, listening| Sound {
            app,
            playing,
            listening,
        };
        let sounds = [
            sound(1, true, false), // Marble
            sound(9, true, false),
            sound(9, true, false),
            sound(5, true, false), // A call, with its microphone in another process
            sound(5, false, true),
            sound(7, false, false),
            sound(3, true, false),
        ];
        assert_eq!(apps(&sounds, 1), [3, 9]);
    }

    /// Plays a system sound at no volume. Run with `cargo test --lib others -- --ignored`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "opens the sound output"]
    fn hears_another_app() {
        let mut child = std::process::Command::new("/usr/bin/afplay")
            .args(["-v", "0", "/System/Library/Sounds/Submarine.aiff"])
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700));
        let playing = mac::sounds().iter().any(|sound| sound.playing);
        let _ = child.wait();
        assert!(playing);
    }
}
