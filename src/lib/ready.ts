// Screens that are built but still need their Spotify request. Each one stays hidden until its
// commands in src-tauri/src/commands/discover.rs work. Then turn it on here.
const wired = {
	radio: false,
	credits: false,
	follow: false,
	coverVideo: false,
	previews: false,
	genres: false,
	devices: false,
};

export type Feature = keyof typeof wired;

/** `bun tauri dev` shows all of them, so they can be worked on. */
const all = !!import.meta.env?.DEV || (typeof localStorage !== "undefined" && localStorage.getItem("ssc:unfinished") === "on");

export const ready = (feature: Feature) => all || wired[feature];
