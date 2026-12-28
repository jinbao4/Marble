import { expect, test } from "bun:test";

test("updates install once, stay quiet when offline and wait for a restart", async () => {
	const previous = { state: globalThis.$state, window: globalThis.window };
	globalThis.$state = Object.assign((value) => value, { raw: (value) => value });
	const calls = [];
	let answer = async () => null;
	globalThis.window = { __TAURI_INTERNALS__: { invoke: async (command) => {
		calls.push(command);
		if (command === "check_update") return answer();
	} } };
	try {
		const { updates } = await import(`../src/lib/updates.svelte.ts?${Math.random()}`);
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const automatic = preferences.values.autoUpdate;
		await updates.check();
		expect(updates.status).toBe("current");
		answer = async () => { throw { kind: "network", message: "Offline" }; };
		await updates.check(true);
		expect([updates.status, updates.error]).toEqual(["current", ""]);
		await updates.check();
		expect([updates.status, updates.error]).toEqual(["failed", "Offline"]);
		// Without automatic updates it only says there's one.
		answer = async () => ({ version: "9.0.0", notes: "New" });
		preferences.values.autoUpdate = false;
		await updates.check(true);
		expect([updates.status, updates.version]).toEqual(["available", "9.0.0"]);
		expect(calls).not.toContain("install_update");
		answer = async () => ({ version: "9.0.0+1", notes: "Fix" });
		await updates.check(true);
		expect(updates.version).toBe("9.0.0.1");
		preferences.values.autoUpdate = true;
		await Promise.all([updates.check(true), updates.check(true)]);
		expect(updates.status).toBe("ready");
		await updates.check();
		await updates.install();
		expect(calls.filter((c) => c === "install_update")).toHaveLength(1);
		expect(calls).not.toContain("restart_app");
		preferences.values.autoUpdate = automatic;
	} finally {
		globalThis.$state = previous.state;
		globalThis.window = previous.window;
	}
});
