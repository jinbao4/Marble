import { attention } from "./attention.svelte";
import { player } from "./player.svelte";
import { preferences } from "./preferences.svelte";
import { ui } from "./ui.svelte";

const EVENTS = ["pointermove", "pointerdown", "wheel", "keydown"] as const;

/** Minutes to wait before the screen saver, or null when it's off. */
export function saverMinutes(choice: string) {
	const minutes = Number.parseInt(choice, 10);
	return minutes > 0 ? minutes : null;
}

/** Opens full screen by itself once Marble has been left alone with music on. */
export function bindSaver() {
	let used = performance.now();
	let timer: ReturnType<typeof setTimeout>;
	const touch = () => (used = performance.now());
	// Checks twice a minute instead of restarting a timer on every mouse move.
	const check = () => {
		timer = setTimeout(check, 30_000);
		// Time spent in another app isn't time left alone.
		if (!attention.focused || !attention.visible) return void touch();
		const minutes = saverMinutes(preferences.values.saver);
		if (!minutes || performance.now() - used < minutes * 60_000) return;
		if (player.now?.playing && !ui.stage && !ui.finder && !ui.news && !ui.credits) ui.stage = "saver";
	};
	timer = setTimeout(check, 30_000);
	for (const name of EVENTS) window.addEventListener(name, touch, { passive: true, capture: true });
	return () => {
		clearTimeout(timer);
		for (const name of EVENTS) window.removeEventListener(name, touch, { capture: true });
	};
}
