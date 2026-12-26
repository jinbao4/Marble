import { getCurrentWindow } from "@tauri-apps/api/window";
import { desktop, loginStart } from "./api";
import { preferences } from "./preferences.svelte";

// Only the main Marble window installs this listener. Account windows still close normally.
export function watchWindow(onError: (error: unknown) => void) {
	if (!desktop()) return;
	const current = getCurrentWindow();
	let disposed = false;
	const warning = current.listen("session-save-failed", () => {
		onError(new Error("Marble couldn’t save your session in Keychain. You may need to sign in next time."));
	}).catch(onError);
	const listener = current.onCloseRequested(async (event) => {
		if (disposed || !preferences.values.minimizeOnClose) return;
		try {
			await current.minimize();
			event.preventDefault();
		} catch (error) {
			onError(error);
		}
	}).catch(onError);
	if (preferences.values.startup === "Minimized") {
		void loginStart().then((login) => {
			if (login && !disposed) return current.minimize();
		}).catch(onError);
	}
	return () => {
		disposed = true;
		void warning.then((stop) => stop?.());
		void listener.then((stop) => stop?.());
	};
}

/** Covers the whole screen at once, without macOS sliding to another space. Returns how to go back. */
export function fillScreen(onError: (error: unknown) => void) {
	if (!desktop()) return () => {};
	const current = getCurrentWindow();
	let left = false;
	// Already full screen the usual way, so there's nothing to change or put back.
	const filled = current.isFullscreen().then(async (already) => {
		if (already || left) return false;
		await current.setSimpleFullscreen(true);
		return true;
	}).catch((error) => {
		onError(error);
		return false;
	});
	return () => {
		left = true;
		void filled.then((changed) => (changed ? current.setSimpleFullscreen(false) : undefined)).catch(onError);
	};
}
