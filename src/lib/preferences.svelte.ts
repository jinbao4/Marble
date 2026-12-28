import { presetNames, presets, readSound, type Sound } from "./equalizer";

const key = "ssc:preferences";
const defaults = {
	showMixes: true,
	hideExplicitSearch: false,
	skipAi: false,
	tagAi: true,
	autoAdvance: true,
	preload: true,
	saveRecents: true,
	showOnSpotify: false,
	rememberQueue: true,
	compactLibrary: false,
	slimLibrary: false,
	openNowPlaying: false,
	ambience: true,
	restWhenAway: true,
	autoQuality: true,
	showLocalFiles: false,
	mediaOverlay: true,
	minimizeOnClose: false,
	autoplay: false,
	djVoice: true,
	autoUpdate: true,
	mono: false,
	normalize: false,
	crossfade: false,
	coverAccent: false,
	revealLyrics: false,
	menuBar: false,
	coverVideo: true,
	fadeVideo: true,
};

export const choices = {
	quality: ["Automatic", "Low", "Normal", "High"],
	level: ["Normal", "Quiet", "Loud"],
	startup: ["No", "Minimized", "Yes"],
	equalizer: presetNames,
	otherSound: ["Keep playing", "Pause", "Pause, then carry on"],
	saver: ["Never", "5 minutes", "10 minutes", "20 minutes"],
	effect: ["Match theme", "Off", "Starry sky", "Turntable", "Both"],
	lyricEffect: ["Off", "Stars", "Sparks", "Petals", "Snow", "Bubbles"],
	clock: ["Off", "Small", "Medium", "Large"],
	clockStyle: ["Rounded", "Bold", "Thin", "Serif"],
	clockShows: ["Time and date", "Only the time"],
	clockHours: ["Automatic", "12 hours", "24 hours"],
} as const;

/** Percent. The normal size is a little under 100 so more fits in the window. */
export const zoom = { normal: 85, min: 60, max: 140, step: 5 };

export type Preference = keyof typeof defaults;
export type Choice = keyof typeof choices;
type Values = typeof defaults & { zoom: number; sound: Sound } & { [K in Choice]: (typeof choices)[K][number] };
export type Quality = Values["quality"];

function load() {
	const values: Values = { ...defaults, zoom: zoom.normal, sound: readSound(null), quality: "Automatic", level: "Normal", startup: "No", equalizer: "Off", otherSound: "Keep playing", saver: "5 minutes", effect: "Match theme", lyricEffect: "Off", clock: "Small", clockStyle: "Rounded", clockShows: "Time and date", clockHours: "Automatic" };
	try {
		const stored = JSON.parse(localStorage.getItem(key) ?? "{}");
		for (const name of Object.keys(defaults) as Preference[]) {
			if (typeof stored?.[name] === "boolean") values[name] = stored[name];
		}
		if (!values.saveRecents && typeof stored?.rememberQueue !== "boolean") values.rememberQueue = false;
		for (const name of Object.keys(choices) as Choice[]) {
			if ((choices[name] as readonly string[]).includes(stored?.[name])) {
				Object.assign(values, { [name]: stored[name] });
			}
		}
		if (stored?.zoom >= zoom.min && stored?.zoom <= zoom.max) values.zoom = Number(stored.zoom);
		values.sound = readSound(stored?.sound);
	} catch {
	}
	return values;
}

class Preferences {
	values = $state(load());
	saveFailed = $state(false);
	privateSession = $state(false);

	toggle(name: Preference) {
		this.values[name] = !this.values[name];
		this.save();
	}

	choose(name: Choice, value: string) {
		if (!(choices[name] as readonly string[]).includes(value)) return;
		Object.assign(this.values, { [name]: value });
		this.save();
	}

	/** What the equalizer does now. */
	get sound(): Sound {
		const { equalizer, sound } = this.values;
		return equalizer === "Custom" ? sound : presets[equalizer];
	}

	/** Moving a bar starts from what's playing now and becomes Custom. */
	tune(change: Partial<Sound>) {
		this.values.sound = readSound({ ...this.sound, ...change });
		this.values.equalizer = "Custom";
		this.save();
	}

	zoomBy(steps: number) {
		this.values.zoom = Math.min(zoom.max, Math.max(zoom.min, this.values.zoom + steps * zoom.step));
		this.save();
	}

	resetZoom() {
		this.values.zoom = zoom.normal;
		this.save();
	}

	private save() {
		try {
			localStorage.setItem(key, JSON.stringify(this.values));
			this.saveFailed = false;
		} catch {
			this.saveFailed = true;
		}
	}
}

export const preferences = new Preferences();
