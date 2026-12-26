import { getCurrentWebview } from "@tauri-apps/api/webview";
import { desktop } from "./api";
import { preferences } from "./preferences.svelte";

export async function applyZoom(percent: number) {
	if (desktop()) await getCurrentWebview().setZoom(percent / 100);
}

export function bindZoom() {
	function key(event: KeyboardEvent) {
		if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
		if (event.key === "+" || event.key === "=") preferences.zoomBy(1);
		else if (event.key === "-" || event.key === "_") preferences.zoomBy(-1);
		else if (event.key === "0") preferences.resetZoom();
		else return;
		event.preventDefault();
	}
	window.addEventListener("keydown", key);
	return () => window.removeEventListener("keydown", key);
}
