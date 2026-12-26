export type News = {
	version: string;
	points: { icon: "sparkles" | "next" | "screen" | "saver" | "light" | "list"; name: string; text: string }[];
};

/** Shown once after each update, newest first. `bun run release` also uses it for the notes on GitHub. */
export const releases: News[] = [
	{
		version: "0.3.1",
		points: [
			{ icon: "next", name: "Songs start sooner", text: "Marble stays connected to Spotify between songs and gets the next one ready earlier." },
			{ icon: "sparkles", name: "What’s new", text: "You’ll see this once after every update. It’s in Settings if you want it again." },
		],
	},
	{
		version: "0.3.0",
		points: [
			{ icon: "screen", name: "Full screen", text: "Press F for a big cover and huge lyrics." },
			{ icon: "saver", name: "Screen saver", text: "Leave music playing and full screen opens by itself. Pick how long it waits in Settings." },
			{ icon: "light", name: "Rests when you switch apps", text: "Lyrics and colours stop moving, so Marble uses less power." },
			{ icon: "list", name: "Quicker playlists", text: "Your playlists open right away, and long ones use less memory." },
		],
	},
];

/** Whether version `a` comes after `b`. */
export function newer(a: string, b: string) {
	const [left, right] = [a, b].map((version) => version.split(".").map((part) => Number.parseInt(part, 10) || 0));
	for (let i = 0; i < 3; i++) {
		if ((left[i] ?? 0) !== (right[i] ?? 0)) return (left[i] ?? 0) > (right[i] ?? 0);
	}
	return false;
}

/**
 * What changed since `seen`, the last version someone read about. Without it, only this version's changes.
 * Never anything newer than the version that's running.
 */
export function newsSince(seen: string | null, current: string, all = releases) {
	return all.filter(({ version }) => (seen ? newer(version, seen) && !newer(version, current) : version === current));
}
