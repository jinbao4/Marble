<script module lang="ts">
	export type Look = "Stars" | "Sparks" | "Petals" | "Snow" | "Bubbles";

	type Style = {
		colours: string[];
		/** Deeper ones for light themes, where pale pieces would vanish. */
		onLight: string[];
		/** Radius in pixels at normal text size. */
		size: [number, number];
		/** How far away a piece starts, and from which side: -1 is above, 1 below, 0 all round. */
		from: number;
		side: -1 | 0 | 1;
		/** After it has landed: speed sideways and down, in pixels a second, and the pull downwards. */
		away: [number, number];
		pull: number;
		/** Milliseconds it stays around after landing. */
		stay: number;
		draw: (g: CanvasRenderingContext2D, colour: string) => void;
	};

	const S = 32;
	function glow(g: CanvasRenderingContext2D, colour: string, middle = "#fff") {
		const fill = g.createRadialGradient(S, S, 0, S, S, S);
		fill.addColorStop(0, middle);
		fill.addColorStop(0.18, colour);
		// Fading to the same colour, not to black, keeps the edge clean.
		fill.addColorStop(1, `${colour}00`);
		g.fillStyle = fill;
		g.fillRect(0, 0, S * 2, S * 2);
	}

	// Each picture is drawn once, 64 pixels wide, then only copied.
	const styles: Record<Look, Style> = {
		Stars: {
			colours: ["#fff6d6", "#cfe0ff", "#ffffff"], onLight: ["#d99a00", "#4f7be0", "#b06fd8"], size: [2.5, 6], from: 70, side: 0, away: [14, 10], pull: 0, stay: 900,
			draw(g, colour) {
				g.globalAlpha = 0.5;
				glow(g, colour);
				g.globalAlpha = 1;
				g.fillStyle = colour;
				g.beginPath();
				for (let i = 0; i < 8; i++) {
					const far = i % 2 ? 4 : S - 2;
					const turn = (i * Math.PI) / 4;
					g.lineTo(S + Math.sin(turn) * far, S - Math.cos(turn) * far);
				}
				g.fill();
			},
		},
		Sparks: {
			colours: ["#ffb347", "#ff7a2f", "#ffe08a"], onLight: ["#f07a00", "#e0431a", "#e8a200"], size: [1.5, 3.5], from: 46, side: 1, away: [70, -90], pull: 190, stay: 700,
			draw: (g, colour) => glow(g, colour, "#fff8e0"),
		},
		Petals: {
			colours: ["#ffc4d6", "#ff9fbd", "#ffe1ea"], onLight: ["#f27aa2", "#e85c8c", "#f7a3bf"], size: [2.4, 4.4], from: 90, side: -1, away: [26, 34], pull: 22, stay: 1500,
			draw(g, colour) {
				g.fillStyle = colour;
				g.beginPath();
				g.moveTo(S, 4);
				g.bezierCurveTo(S + 30, 14, S + 22, 52, S, 60);
				g.bezierCurveTo(S - 22, 52, S - 30, 14, S, 4);
				g.fill();
				g.strokeStyle = "#ffffff80";
				g.lineWidth = 2;
				g.beginPath();
				g.moveTo(S, 14);
				g.quadraticCurveTo(S + 5, 32, S, 52);
				g.stroke();
			},
		},
		Snow: {
			colours: ["#ffffff", "#e3efff"], onLight: ["#6f9fe0", "#8fb6ec"], size: [1.8, 4.5], from: 80, side: -1, away: [12, 30], pull: 6, stay: 1500,
			draw: (g, colour) => glow(g, colour),
		},
		Bubbles: {
			colours: ["#bfe6ff", "#e6d4ff", "#d2fff2"], onLight: ["#3b9ad6", "#8d68d6", "#2fa98a"], size: [2.2, 5.5], from: 70, side: 1, away: [16, -44], pull: -14, stay: 1200,
			draw(g, colour) {
				g.strokeStyle = colour;
				g.lineWidth = 4;
				g.globalAlpha = 0.9;
				g.beginPath();
				g.arc(S, S, S - 5, 0, Math.PI * 2);
				g.stroke();
				g.fillStyle = colour;
				g.globalAlpha = 0.16;
				g.fill();
				g.fillStyle = "#fff";
				g.globalAlpha = 0.9;
				g.beginPath();
				g.ellipse(S - 10, S - 12, 7, 4, -0.7, 0, Math.PI * 2);
				g.fill();
			},
		},
	};

	function pictures({ colours, onLight, draw }: Style) {
		const light = getComputedStyle(document.documentElement).getPropertyValue("--ambience-brightness").trim() === "1";
		return (light ? onLight : colours).map((colour) => {
			const canvas = document.createElement("canvas");
			canvas.width = canvas.height = S * 2;
			draw(canvas.getContext("2d")!, colour);
			return canvas;
		});
	}

	/** Points inside the letters of a word, as fractions of its box. */
	function letterPoints(word: HTMLElement, width: number, height: number, many: number) {
		const canvas = document.createElement("canvas");
		const scale = Math.min(1, 40 / height);
		canvas.width = Math.max(1, Math.ceil(width * scale));
		canvas.height = Math.max(1, Math.ceil(height * scale));
		const g = canvas.getContext("2d", { willReadFrequently: true })!;
		const { fontWeight, fontFamily } = getComputedStyle(word);
		// The box is taller than the letters, so fit by width instead of trusting the font size.
		g.font = `${fontWeight} 40px ${fontFamily}`;
		const text = word.textContent ?? "";
		const size = (40 * canvas.width) / Math.max(1, g.measureText(text).width);
		g.font = `${fontWeight} ${size}px ${fontFamily}`;
		// Sits in its box the way the page sets it.
		const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: down } = g.measureText(text);
		g.fillText(text, 0, (canvas.height + up - down) / 2);
		const { data } = g.getImageData(0, 0, canvas.width, canvas.height);
		const inside: number[] = [];
		for (let i = 3; i < data.length; i += 4) if (data[i] > 120) inside.push((i - 3) / 4);
		return Array.from({ length: inside.length ? many : 0 }, () => {
			const at = inside[Math.floor(Math.random() * inside.length)];
			return { x: (at % canvas.width) / canvas.width, y: Math.floor(at / canvas.width) / canvas.height };
		});
	}
</script>

<script lang="ts">
	import { onDestroy } from "svelte";

	/** Pieces fly in and gather on each word as it's sung, then drift off. */
	let { look, list, active, sung, resting }: {
		look: Look;
		list: HTMLElement | undefined;
		active: number;
		sung: number;
		resting: boolean;
	} = $props();

	type Piece = { x: number; y: number; dx: number; dy: number; start: number; land: number; size: number; vx: number; vy: number; turn: number; spin: number; picture: HTMLCanvasElement };
	const MOST = 420;
	const between = (low: number, high: number) => low + Math.random() * (high - low);

	let canvas = $state<HTMLCanvasElement>();
	let width = $state(0);
	let height = $state(0);
	let words: { word: HTMLElement; pieces: Piece[] }[] = [];
	let frame = 0;
	const style = $derived(styles[look]);
	const drawn = $derived(pictures(style));
	// Soft shapes don't need every pixel of a sharp screen.
	const sharp = Math.min(1.5, globalThis.devicePixelRatio || 1);

	function gather(word: HTMLElement) {
		const box = word.getBoundingClientRect();
		if (!box.width || !box.height) return;
		const now = performance.now();
		const time = Math.min(1200, parseFloat(word.style.getPropertyValue("--sweep")) || 300);
		const scale = Math.min(2.2, Math.max(0.8, box.height / 44));
		const room = MOST - words.reduce((sum, { pieces }) => sum + pieces.length, 0);
		const many = Math.min(room, Math.round(Math.min(64, 10 + box.width / 5)));
		if (many <= 0) return;
		const pieces = letterPoints(word, box.width, box.height, many).map(({ x, y }): Piece => {
			const angle = style.side ? between(-0.9, 0.9) + (style.side < 0 ? -Math.PI / 2 : Math.PI / 2) : between(0, Math.PI * 2);
			const far = between(0.4, 1) * style.from * scale;
			// Pieces land from left to right, along with the colour that sweeps over the word.
			const land = now + Math.max(170, x * time + between(0, 90));
			return {
				x, y, dx: Math.cos(angle) * far, dy: Math.sin(angle) * far,
				start: Math.max(now, land - between(220, 420)), land,
				size: between(...style.size) * scale,
				vx: between(-1, 1) * style.away[0] * scale, vy: between(0.5, 1.2) * style.away[1] * scale,
				turn: between(0, Math.PI * 2), spin: between(-2.5, 2.5),
				picture: drawn[Math.floor(Math.random() * drawn.length)],
			};
		});
		if (pieces.length) words.push({ word, pieces });
		frame ||= requestAnimationFrame(draw);
	}

	function draw(now: number) {
		frame = 0;
		const g = canvas?.getContext("2d");
		if (!canvas || !g) return;
		g.setTransform(sharp, 0, 0, sharp, 0, 0);
		g.clearRect(0, 0, width, height);
		const { stay, pull } = style;
		words = words.filter((group) => group.word.isConnected && (group.pieces = group.pieces.filter((piece) => now < piece.land + stay)).length);
		if (!words.length) return;
		const page = canvas.getBoundingClientRect();
		for (const { word, pieces } of words) {
			// The lines scroll while pieces are in the air, so they follow the word.
			const box = word.getBoundingClientRect();
			const left = box.left - page.left;
			const top = box.top - page.top;
			for (const piece of pieces) {
				if (now < piece.start) continue;
				let x = left + piece.x * box.width;
				let y = top + piece.y * box.height;
				let clear: number;
				if (now < piece.land) {
					const done = (now - piece.start) / (piece.land - piece.start);
					const gap = (1 - done) ** 3;
					x += piece.dx * gap;
					y += piece.dy * gap;
					clear = Math.min(1, done * 2.5);
				} else {
					const gone = (now - piece.land) / 1000;
					x += piece.vx * gone;
					y += piece.vy * gone + (pull * gone * gone) / 2;
					clear = (1 - (gone * 1000) / stay) ** 2;
				}
				const turn = piece.turn + (piece.spin * now) / 1000;
				const [cos, sin] = [Math.cos(turn) * sharp, Math.sin(turn) * sharp];
				g.globalAlpha = Math.max(0, clear) * 0.9;
				g.setTransform(cos, sin, -sin, cos, x * sharp, y * sharp);
				g.drawImage(piece.picture, -piece.size, -piece.size, piece.size * 2, piece.size * 2);
			}
		}
		g.globalAlpha = 1;
		frame = requestAnimationFrame(draw);
	}

	function clear() {
		cancelAnimationFrame(frame);
		frame = 0;
		words = [];
		canvas?.getContext("2d")?.clearRect(0, 0, canvas.width, canvas.height);
	}

	$effect(() => {
		if (resting) return clear();
		if (active < 0 || sung < 1) return;
		const word = list?.children[active]?.querySelector<HTMLElement>(".lyric-word.now");
		if (word) gather(word);
	});
	onDestroy(clear);
</script>

<div bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true" class="pointer-events-none absolute inset-0 z-10 overflow-hidden">
	<canvas bind:this={canvas} width={Math.round(width * sharp)} height={Math.round(height * sharp)} class="size-full"></canvas>
</div>
