import { windowShown } from "./api";
import { preferences } from "./preferences.svelte";
import { ui } from "./ui.svelte";

/** Whether anyone is looking. Lyrics, glows and stars stop moving when nobody is. The music doesn't. */
class Attention {
	focused = $state(true);
	visible = $state(true);
	#shown = true;

	/** Full screen on a second display keeps moving while you use another app. */
	get resting() {
		return !this.visible || (preferences.values.restWhenAway && !this.focused && !ui.stage);
	}

	watch() {
		const look = () => {
			this.focused = document.hasFocus();
			this.visible = this.#shown && document.visibilityState !== "hidden";
		};
		const ask = () => void windowShown().then((shown) => {
			this.#shown = shown;
			look();
		}, () => { /* Keep moving rather than freeze by mistake. */ });
		look();
		ask();
		// Nothing tells Marble when another window covers it, so it checks.
		const asking = setInterval(ask, 500);
		window.addEventListener("focus", look);
		window.addEventListener("blur", look);
		document.addEventListener("visibilitychange", look);
		return () => {
			clearInterval(asking);
			window.removeEventListener("focus", look);
			window.removeEventListener("blur", look);
			document.removeEventListener("visibilitychange", look);
		};
	}
}

export const attention = new Attention();
