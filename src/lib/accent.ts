import { contrast, mix } from "./theme";

const BINS = 24;
const STRONG = 0.22;

function hsl(r: number, g: number, b: number) {
	const high = Math.max(r, g, b), low = Math.min(r, g, b), span = high - low;
	const light = (high + low) / 2;
	if (!span) return { hue: 0, colour: 0, light };
	const hue = high === r ? ((g - b) / span + 6) % 6 : high === g ? (b - r) / span + 2 : (r - g) / span + 4;
	return { hue: hue / 6, colour: span, light };
}

const hex = (rgb: number[]) => `#${rgb.map((n) => Math.round(n).toString(16).padStart(2, "0")).join("")}`;

/** The colour that stands out most in a picture's RGBA pixels, or null for a grey one. */
export function mainColour(pixels: ArrayLike<number>): string | null {
	const bins = Array.from({ length: BINS }, () => ({ weight: 0, rgb: [0, 0, 0] }));
	for (let i = 0; i < pixels.length; i += 4) {
		const [r, g, b] = [pixels[i], pixels[i + 1], pixels[i + 2]];
		const { hue, colour, light } = hsl(r / 255, g / 255, b / 255);
		if (colour < STRONG) continue;
		// Strong colours in the middle count most, so a dark blue shadow doesn't beat a red jacket.
		const weight = colour ** 2 * (1 - Math.abs(light - 0.55));
		const bin = bins[Math.floor(hue * BINS) % BINS];
		bin.weight += weight;
		[r, g, b].forEach((n, c) => (bin.rgb[c] += n * weight));
	}
	// Neighbouring hues belong together. Without this a colour split over two bins loses.
	const at = (i: number) => bins[(i + BINS) % BINS];
	const near = bins.map((_, i) => at(i).weight + (at(i - 1).weight + at(i + 1).weight) / 2);
	const best = near.indexOf(Math.max(...near));
	const { weight, rgb } = bins[best].weight ? bins[best] : at(best + 1);
	// A tiny splash of colour on a grey cover isn't its colour.
	if (weight < (pixels.length / 4) * 0.004) return null;
	return hex(rgb.map((n) => n / weight));
}

/** The same colour, moved towards white or black until it's easy to see on `background`. */
export function readable(colour: string, background: string): string {
	const towards = contrast("#ffffff", background) > contrast("#000000", background) ? "#ffffff" : "#000000";
	for (let amount = 0; amount < 1; amount += 0.05) {
		const moved = mix(colour, towards, amount);
		if (contrast(moved, background) >= 5) return moved;
	}
	return towards;
}

const SIZE = 32;

/** Reads the main colour of a cover. Null when it's grey or the picture can't be read. */
export function coverColour(src: string): Promise<string | null> {
	return new Promise((resolve) => {
		const image = new Image();
		image.crossOrigin = "anonymous";
		image.onload = () => {
			const canvas = document.createElement("canvas");
			canvas.width = canvas.height = SIZE;
			const context = canvas.getContext("2d", { willReadFrequently: true });
			context?.drawImage(image, 0, 0, SIZE, SIZE);
			image.src = "";
			try {
				resolve(context && mainColour(context.getImageData(0, 0, SIZE, SIZE).data));
			} catch {
				resolve(null);
			}
		};
		image.onerror = () => resolve(null);
		image.src = src;
	});
}
