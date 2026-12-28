import { expect, test } from "bun:test";
import { version } from "../package.json";
import { newer, newsSince, releases, shown } from "../src/lib/whatsNew.ts";

const all = ["0.10.0", "0.9.1", "0.9.0"].map((version) => ({ version, points: [] }));
const since = (seen, current) => newsSince(seen, current, all).map(({ version }) => version);

test("this version has something to show, newest first", () => {
	expect(releases[0].version).toBe(shown(version));
	expect(releases.every(({ version }, i) => !i || newer(releases[i - 1].version, version))).toBe(true);
	expect(releases.every(({ points }) => points.length)).toBe(true);
});

test("a small fix sits between two versions", () => {
	expect(shown("0.4.2+1")).toBe("0.4.2.1");
	expect(shown("0.4.2")).toBe("0.4.2");
	expect(newer("0.4.2.1", "0.4.2")).toBe(true);
	expect(newer("0.4.2", "0.4.2.1")).toBe(false);
	expect(newer("0.4.3", "0.4.2.1")).toBe(true);
	expect(newer("0.4.2.1", "0.4.2.1")).toBe(false);
});

test("shows every version that was skipped, and nothing newer than the one running", () => {
	expect(since("0.9.0", "0.10.0")).toEqual(["0.10.0", "0.9.1"]);
	expect(since("0.9.0", "0.9.1")).toEqual(["0.9.1"]);
	expect(since("0.10.0", "0.9.1")).toEqual([]);
	expect(since(null, "0.9.1")).toEqual(["0.9.1"]);
});

test("opens once after an update and never on a first launch", async () => {
	const previous = { state: globalThis.$state, storage: globalThis.localStorage };
	globalThis.$state = Object.assign((value) => value, { raw: (value) => value });
	const saved = new Map();
	globalThis.localStorage = { getItem: (key) => saved.get(key) ?? null, setItem: (key, value) => saved.set(key, value) };
	try {
		const { updates } = await import("../src/lib/updates.svelte.ts");
		const { ui } = await import("../src/lib/ui.svelte.ts");
		ui.news = false;
		updates.welcome(version, false);
		expect([ui.news, saved.get("ssc:seen-version")]).toEqual([false, shown(version)]);
		// Someone who used Marble before this existed.
		saved.clear();
		updates.welcome(version, true);
		expect([ui.news, updates.news.length]).toEqual([true, 1]);
		// Quitting without closing it shows it again. Closing it doesn't.
		expect(saved.size).toBe(0);
		updates.closeNews();
		updates.welcome(version, true);
		expect(ui.news).toBe(false);
		updates.openNews();
		expect(ui.news).toBe(true);
		updates.closeNews();
	} finally {
		globalThis.$state = previous.state;
		globalThis.localStorage = previous.storage;
	}
});
