import { desktop, mac, setShortcuts } from "./api";

export const shortcutActions = [
	{ id: "toggle", name: "Play or pause" },
	{ id: "next", name: "Next song" },
	{ id: "previous", name: "Previous song" },
	{ id: "show", name: "Show Marble" },
] as const;
export type ShortcutAction = (typeof shortcutActions)[number]["id"];
export type Keys = Partial<Record<ShortcutAction, string>>;

const KEY = "ssc:shortcuts";
const MODIFIERS = /^(Control|Alt|Shift|Meta|OS|Fn|CapsLock)/;
const symbols: Record<string, string> = {
	ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Space: "Space", Comma: ",", Period: ".", Slash: "/",
	Semicolon: ";", Quote: "'", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Backquote: "`", Minus: "-", Equal: "=", Enter: "↵",
};

type Press = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

/** The keys held down, such as "alt+super+KeyP". Null until they'd make a shortcut that's safe in every app. */
export function shortcutFrom({ code, ctrlKey, altKey, shiftKey, metaKey }: Press): string | null {
	if (!code || MODIFIERS.test(code)) return null;
	const single = /^F\d+$/.test(code);
	if (!single && !ctrlKey && !altKey && !metaKey) return null;
	return [ctrlKey && "control", altKey && "alt", shiftKey && "shift", metaKey && "super", code].filter(Boolean).join("+");
}

/** The same keys the way they're printed: "⌥ ⌘ P" on a Mac, "Alt Ctrl P" elsewhere. */
export function shortcutText(keys: string, onMac = mac): string {
	const names: Record<string, string> = onMac
		? { control: "⌃", alt: "⌥", shift: "⇧", super: "⌘" }
		: { control: "Ctrl", alt: "Alt", shift: "Shift", super: "Win" };
	return keys.split("+").map((key) => names[key] ?? symbols[key] ?? key.replace(/^(Key|Digit|Numpad)/, "")).join(" ");
}

function load(): Keys {
	try {
		const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? "{}");
		return Object.fromEntries(shortcutActions.flatMap(({ id }) => {
			const keys = (saved as Keys | null)?.[id];
			return typeof keys === "string" && keys ? [[id, keys]] : [];
		}));
	} catch {
		return {};
	}
}

/** Shortcuts that work while you use other apps. None are set until you pick them. */
class Shortcuts {
	keys = $state.raw<Keys>(load());
	/** Actions whose keys another app already took. */
	taken = $state.raw<string[]>([]);

	async start() {
		if (desktop()) this.taken = await setShortcuts(this.keys as Record<string, string>);
	}

	/** Lets go of every shortcut while new keys are being pressed. */
	async pause() {
		if (desktop()) await setShortcuts({});
	}

	async set(action: ShortcutAction, keys: string | null) {
		// The same keys can only do one thing.
		const rest = Object.entries(this.keys).filter(([id, used]) => id !== action && used !== keys);
		this.keys = Object.fromEntries(keys ? [...rest, [action, keys]] : rest);
		try { localStorage.setItem(KEY, JSON.stringify(this.keys)); } catch { /* This session only. */ }
		await this.start();
	}
}

export const shortcuts = new Shortcuts();
