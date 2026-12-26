// Switches for whole screens. Set one to false to hide it if Spotify changes something and it breaks.
// Their commands are in src-tauri/src/commands/discover.rs.
const wired = {
	radio: true,
	credits: true,
	follow: true,
	coverVideo: true,
	previews: true,
	genres: true,
	devices: true,
};

export type Feature = keyof typeof wired;

export const ready = (feature: Feature) => wired[feature];
