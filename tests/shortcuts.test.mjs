import { expect, test } from "bun:test";

test("a shortcut needs a real key and something held down", async () => {
	const before = globalThis.$state;
	globalThis.$state = Object.assign((value) => value, { raw: (value) => value });
	try {
		const { shortcutFrom, shortcutText } = await import("../src/lib/shortcuts.svelte.ts");
		const press = (code, ...held) => shortcutFrom({ code, ctrlKey: held.includes("c"), altKey: held.includes("a"), shiftKey: held.includes("s"), metaKey: held.includes("m") });
		expect(press("KeyP", "a", "m")).toBe("alt+super+KeyP");
		expect(press("F8")).toBe("F8");
		expect(press("MetaLeft", "m")).toBeNull();
		// Letters you type every day can't be taken from other apps.
		expect(press("KeyP")).toBeNull();
		expect(press("KeyP", "s")).toBeNull();
		expect(shortcutText("control+alt+shift+super+ArrowRight", true)).toBe("⌃ ⌥ ⇧ ⌘ →");
		expect(shortcutText("control+Digit1", false)).toBe("Ctrl 1");
	} finally {
		globalThis.$state = before;
	}
});
