import { getVersion } from "@tauri-apps/api/app";
import { checkUpdate, desktop, errorText, installUpdate, restartApp } from "./api";
import { player } from "./player.svelte";
import { preferences } from "./preferences.svelte";

const FIRST_MS = 10_000;
const EVERY_MS = 6 * 60 * 60 * 1000;

/** Looks for new versions on GitHub. Marble never restarts by itself. */
class Updates {
	status = $state<"idle" | "checking" | "current" | "available" | "installing" | "ready" | "failed">("idle");
	/** The version that's running. */
	current = $state("");
	/** The newer one, once found. */
	version = $state("");
	notes = $state("");
	error = $state("");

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

	start() {
		if (!desktop()) return;
		void getVersion().then((version) => (this.current = version), () => {});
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
