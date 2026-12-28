/** What each bar changes, in Hz. The first and last also take everything past them. */
export const bands = [60, 150, 400, 1000, 2400, 6000, 14000] as const;
/** The most a bar goes up or down, and the most the whole song is turned up. Decibels. */
export const RANGE = 12;

export type Sound = { bands: number[]; boost: number };

const flat: Sound = { bands: bands.map(() => 0), boost: 0 };
export const presets = {
	Off: flat,
	"Bass boost": { bands: [6, 5, 2, 0, 0, 0, 0], boost: 0 },
	"Super loud bass": { bands: [12, 9, 2, 0, 2, 3, 3], boost: 9 },
	Vocals: { bands: [-3, -2, 0, 4, 4, 2, 0], boost: 0 },
	"Treble boost": { bands: [0, 0, 0, 0, 2, 5, 6], boost: 0 },
} satisfies Record<string, Sound>;
export const presetNames = [...Object.keys(presets), "Custom"] as [...(keyof typeof presets)[], "Custom"];

const within = (value: unknown, low: number) =>
	typeof value === "number" && Number.isFinite(value) ? Math.min(RANGE, Math.max(low, Math.round(value))) : 0;

/** Saved bars, with anything broken put back to the middle. */
export function readSound(saved: unknown): Sound {
	const { bands: levels, boost } = (saved ?? {}) as Partial<Sound>;
	return { bands: bands.map((_, i) => within(Array.isArray(levels) ? levels[i] : 0, -RANGE)), boost: within(boost, 0) };
}

/** Only turning something up can push a song past what speakers can play. */
export const needsLimit = ({ bands, boost }: Sound) => boost > 0 || bands.some((level) => level > 0);

/** Rounds off the very loudest peaks, so they never crackle. */
export function softClip(size = 2049): Float32Array<ArrayBuffer> {
	const knee = 0.8;
	return Float32Array.from({ length: size }, (_, i) => {
		const x = (i / (size - 1)) * 2 - 1;
		const loud = Math.abs(x);
		return loud <= knee ? x : Math.sign(x) * (knee + (1 - knee) * Math.tanh((loud - knee) / (1 - knee)));
	});
}

export const bandName = (hz: number) => (hz < 1000 ? String(hz) : `${hz / 1000}k`);
export const levelName = (level: number) => (level > 0 ? `+${level}` : String(level).replace("-", "−"));
