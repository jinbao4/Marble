import { bands, needsLimit, softClip, type Sound } from "./equalizer";

type Settings = { mono: boolean; normalize: boolean; sound: Sound };

/** The sound settings, as one chain. `input` takes the song and `output` gives the result. */
export class SoundChain {
	readonly input: GainNode;
	readonly output: WaveShaperNode;
	#context: BaseAudioContext;
	#even: DynamicsCompressorNode;
	#bars: BiquadFilterNode[];
	#boost: GainNode;
	#limit: DynamicsCompressorNode;
	#curve = softClip();

	constructor(context: BaseAudioContext) {
		this.#context = context;
		this.input = context.createGain();
		this.#even = context.createDynamicsCompressor();
		this.#bars = bands.map((hz, i) => {
			const bar = context.createBiquadFilter();
			bar.type = i === 0 ? "lowshelf" : i === bands.length - 1 ? "highshelf" : "peaking";
			// A shelf is only halfway up at its own frequency, so the end bars start a little further in.
			bar.frequency.value = i === 0 ? hz * 1.7 : i === bands.length - 1 ? hz / 1.4 : hz;
			bar.Q.value = 0.9;
			return bar;
		});
		this.#boost = context.createGain();
		this.#limit = context.createDynamicsCompressor();
		this.#limit.attack.value = 0.002;
		this.#limit.release.value = 0.15;
		this.output = context.createWaveShaper();
		[this.input, this.#even, ...this.#bars, this.#boost, this.#limit, this.output].reduce((from, to) => (from.connect(to), to));
	}

	update({ mono, normalize, sound }: Settings) {
		// Gliding there keeps a dragged bar from clicking.
		const glide = (param: AudioParam, value: number) => param.setTargetAtTime(value, this.#context.currentTime, 0.02);
		this.input.channelCountMode = mono ? "explicit" : "max";
		this.input.channelCount = mono ? 1 : 2;
		this.#even.threshold.value = normalize ? -20 : 0;
		this.#even.ratio.value = normalize ? 4 : 1;
		this.#even.knee.value = normalize ? 12 : 0;
		this.#bars.forEach((bar, i) => glide(bar.gain, sound.bands[i]));
		glide(this.#boost.gain, 10 ** (sound.boost / 20));
		const limit = needsLimit(sound);
		this.#limit.threshold.value = limit ? -6 : 0;
		this.#limit.ratio.value = limit ? 20 : 1;
		this.#limit.knee.value = 0;
		this.output.curve = limit ? this.#curve : null;
	}
}

// Only user-selected files are routed through Web Audio. The WebKit streaming
// element keeps its own native output and is never connected to this graph.
export class LocalAudio {
	#context = new AudioContext();
	#chain = new SoundChain(this.#context);
	#fade = this.#context.createGain();
	#address = "";

	constructor(readonly audio: HTMLAudioElement) {
		const context = this.#context;
		context.createMediaElementSource(audio).connect(this.#chain.input);
		this.#chain.output.connect(this.#fade).connect(context.destination);
		void context.resume();
	}

	update(settings: Settings) {
		this.#chain.update(settings);
	}

	/** Plays from an address made only for this. It's released with the song. */
	open(address: string) {
		this.#address = address;
		this.audio.src = address;
	}

	fadeOut(seconds: number) {
		const context = this.#context;
		const gain = this.#fade.gain;
		gain.cancelScheduledValues(context.currentTime);
		gain.setValueAtTime(1, context.currentTime);
		gain.linearRampToValueAtTime(0, context.currentTime + seconds);
	}

	fadeIn(seconds: number) {
		const gain = this.#fade.gain;
		gain.setValueAtTime(0, this.#context.currentTime);
		gain.linearRampToValueAtTime(1, this.#context.currentTime + seconds);
	}

	close() {
		this.audio.pause();
		this.audio.removeAttribute("src");
		this.audio.load();
		if (this.#address) URL.revokeObjectURL(this.#address);
		void this.#context.close();
	}
}
