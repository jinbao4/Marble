import { getVersion } from "@tauri-apps/api/app";
import { checkUpdate, desktop, errorText, installUpdate, restartApp } from "./api";
import { player } from "./player.svelte";
import { preferences } from "./preferences.svelte";
import { ui } from "./ui.svelte";
import { newsSince, releases, type News } from "./whatsNew";

const FIRST_MS = 10_000;
const EVERY_MS = 6 * 60 * 60 * 1000;
const SEEN = "ssc:seen-version";

// Marble saves these on its very first launch, so they don't mean it was used before.
const FROM_START = ["ssc:themes", "ssc:greeting", "ssc:home"];
const usedBefore = (() => {
	try { return Object.keys(localStorage).some((key) => key.startsWith("ssc:") && !FROM_START.includes(key)); } catch { return false; }
})();

/** Looks for new versions on GitHub. Marble never restarts by itself. */
class Updates {
	status = $state<"idle" | "checking" | "current" | "available" | "installing" | "ready" | "failed">("idle");
	/** The version that's running. */
	current = $state("");
	/** The newer one, once found. */
	version = $state("");
	notes = $state("");
	error = $state("");
	/** What the What’s new pop-up shows. */
	news = $state<News[]>([]);

	get busy() { return this.status === "checking" || this.status === "installing"; }

	/** `quiet` is for checks nobody asked for: being offline then isn't worth a message. */
	async check(quiet = false) {
		// A downloaded update only needs a restart. Checking again would download it twice.
		if (this.busy || this.status === "ready") return;
		const before = this.status;
		this.status = "checking";
		this.error = "";
		try {
			const found = await checkUpdate();
			this.version = found?.version ?? "";
			this.notes = found?.notes ?? "";
			this.status = found ? "available" : "current";
		} catch (error) {
			this.status = quiet ? before : "failed";
			if (!quiet) this.error = errorText(error);
		}
		if (this.status === "available" && preferences.values.autoUpdate) await this.install();
	}

	async install() {
		if (this.busy || this.status === "ready") return;
		this.status = "installing";
		this.error = "";
		try {
			await installUpdate();
			this.status = "ready";
		} catch (error) {
			this.status = "failed";
			this.error = errorText(error);
		}
	}

	restart() {
		// The song and the place in it come back, paused.
		player.checkpoint(true);
		return restartApp();
	}

	/** Opens What's new the first time a new version runs. Someone new to Marble doesn't need it. */
	welcome(version: string, used = usedBefore) {
		this.current = version;
		try {
			const seen = localStorage.getItem(SEEN);
			if (seen === version) return;
			this.news = seen || used ? newsSince(seen, version) : [];
			if (this.news.length) ui.news = true;
			else localStorage.setItem(SEEN, version);
		} catch { /* Without storage it would open on every launch. */ }
	}

	/** The latest changes again, from Settings. */
	openNews() {
		this.news = newsSince(null, this.current);
		if (!this.news.length) this.news = releases.slice(0, 1);
		ui.news = true;
	}

	closeNews() {
		ui.news = false;
		try { localStorage.setItem(SEEN, this.current); } catch { /* Session only. */ }
	}

	start() {
		if (!desktop()) return;
		void getVersion().then((version) => this.welcome(version), () => {});
		// A development build isn't an app that can be swapped.
		if (import.meta.env.DEV) return;
		const first = window.setTimeout(() => void this.check(true), FIRST_MS);
		const timer = window.setInterval(() => void this.check(true), EVERY_MS);
		return () => {
			window.clearTimeout(first);
			window.clearInterval(timer);
		};
	}
}

export const updates = new Updates();
