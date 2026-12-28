export type News = {
	version: string;
	points: { icon: "ban" | "compass" | "radio" | "video" | "sparkles" | "moon" | "monitor" | "sort" | "clock" | "click" | "keyboard" | "next" | "screen" | "saver" | "light" | "list"; name: string; text: string }[];
};

/** Shown once after each update, newest first. `bun run release` also uses it for the notes on GitHub. */
export const releases: News[] = [
	{
		version: "0.4.3",
		points: [
			{ icon: "radio", name: "Show it on Discord", text: "Songs you play in Marble can show as your Spotify status, on Discord too. Turn it on under History in Settings, with Spotify linked in Discord." },
			{ icon: "radio", name: "Pick songs on the web", text: "With that on, choose Marble as the device in Spotify’s web player. Songs you pick there play here." },
			{ icon: "list", name: "Change your playlists", text: "Right-click a song to add it to a playlist. In your own playlists you can drag songs by their number, take them out, or rename the playlist." },
			{ icon: "compass", name: "Cleaner search", text: "Songs, artists and albums come first. Playlists that only copy a song’s name or cover stay out of the way." },
			{ icon: "sort", name: "More in your library", text: "Saved albums and followed artists have their own tabs. Right-click a folder to shuffle it or give it a picture." },
			{ icon: "sparkles", name: "Make Home yours", text: "Choose Edit Home at the bottom to hide or move parts. New music from artists you follow is there too." },
			{ icon: "monitor", name: "Room in small windows", text: "Lists, covers and controls fit better when Marble’s window is small." },
			{ icon: "video", name: "Videos in full screen", text: "Cover videos fill the left side and fade into the background. Turn it off in Settings to keep them in a box." },
			{ icon: "sparkles", name: "Likes work again", text: "Liking a song or following an artist no longer shows a 429 error when it worked." },
		],
	},
	{
		version: "0.4.2.1",
		points: [
			{ icon: "next", name: "Restart keeps playing", text: "Press Restart after an update and your song carries on from the same spot." },
			{ icon: "sparkles", name: "A calmer look", text: "Softer colours behind the music, straighter columns, and matching covers and headings." },
			{ icon: "ban", name: "AI tag", text: "Songs by artists on a public AI list get a small AI mark. Turn it off under Never play in Settings." },
			{ icon: "video", name: "Tidier covers", text: "Still covers sit in their own box. Cover videos fade into the side panel, and you can turn that off in Settings." },
		],
	},
	{
		version: "0.4.2",
		points: [
			{ icon: "ban", name: "Never play", text: "Right-click a song to skip it, or its artist, from now on. Settings can skip AI artists too." },
			{ icon: "list", name: "Also in", text: "When a playlist has room, small covers show which of your other playlists each song is in." },
			{ icon: "next", name: "See what’s next", text: "Point at the Next button to see the next song." },
		],
	},
	{
		version: "0.4.1",
		points: [
			{ icon: "compass", name: "Discover and genres", text: "Open Search to swipe through short clips, or browse every genre." },
			{ icon: "radio", name: "Radio, credits and follow", text: "Start a radio from any song or artist, see who made it, and follow them." },
			{ icon: "video", name: "Cover videos", text: "Songs that have a looping video play it in place of the cover. Turn it off in Settings." },
		],
	},
	{
		version: "0.4.0",
		points: [
			{ icon: "moon", name: "Sleep timer", text: "Fade out after a while, or stop when the song ends. It’s in the ⋯ menu by the volume." },
			{ icon: "monitor", name: "Lyrics window", text: "Keep the lyrics open beside your work. With a second display, they fill it." },
			{ icon: "sparkles", name: "Lyric effects", text: "Words gather out of stars, sparks, petals, snow or bubbles. Pick one in Settings." },
			{ icon: "sort", name: "Sort playlists", text: "By title, artist, album or length. Marble remembers each one." },
			{ icon: "clock", name: "Clock in full screen", text: "The screen saver has it too. Right-click there to change its size and style." },
			{ icon: "click", name: "Right-click menus", text: "On songs, playlists, albums and artists. Copy link is in there now." },
			{ icon: "keyboard", name: "Control it from anywhere", text: "Set shortcuts that work in other apps, or add Marble to the menu bar." },
			{ icon: "next", name: "Songs start sooner", text: "Marble stays connected between songs, and tries again when Spotify’s server fails." },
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

/** Updates only understand three numbers, so a small fix is stored as 0.4.2+1. People see 0.4.2.1. */
export const shown = (version: string) => version.replace("+", ".");

export function newer(a: string, b: string) {
	const [left, right] = [a, b].map((version) => version.split(".").map((part) => Number.parseInt(part, 10) || 0));
	for (let i = 0; i < 4; i++) {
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
