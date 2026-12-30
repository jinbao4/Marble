import {
	authStatus,
	connectUpdate,
	errorText,
	fairplayCertificate,
	fairplayLicense,
	mac,
	nowPlaying,
	resolveMedia,
	resolveEpisode,
	songAddress,
	search,
	toAppError,
	widevineCertificate,
	widevineLicense,
} from "./api";
import { ConnectReporter } from "./connect";
import { inFolder, isLocal } from "./localFiles.svelte";
import { LocalAudio, StreamAudio } from "./localAudio";
import { blocks } from "./blocks.svelte";
import { preferences, type Quality } from "./preferences.svelte";
import { playlistPlays } from "./playlistPlays";
import { recents } from "./recents.svelte";
import { Queue } from "./queue";
import { keepPlaying, PlaybackMemory, wasPlaying } from "./resume";
import type { NowPlaying, Playlist, Segments, Track } from "./types";
import { feed, hasWidevine, shapesStreams, widevineKeys } from "./widevine";

export type PlayerAction = { action: "toggle" | "seek" | "volume"; value?: number };

const episode = (uri?: string) => !!uri?.startsWith("spotify:episode:");

interface WebKitMediaSession extends EventTarget {
	update(data: Uint8Array): void;
	close(): void;
}

/** What unlocks a song: Apple's kind on a Mac, the standard one elsewhere. */
type KeySession = WebKitMediaSession | MediaKeySession;

const closeSession = (session: KeySession) => {
	// A standard session can refuse to close when it never started. That's fine.
	void Promise.resolve(session.close()).catch(() => {});
};

interface WebKitMediaKeys {
	createSession(type: string, data: Uint8Array): WebKitMediaSession;
}

interface WebKitMediaKeysConstructor {
	new (keySystem: string): WebKitMediaKeys;
}

interface WebKitNeedKeyEvent extends Event {
	initData: ArrayBuffer;
}

interface KeyMessageEvent extends Event {
	message: ArrayBuffer;
}

interface WebKitAudio extends HTMLAudioElement {
	webkitKeys?: WebKitMediaKeys;
	webkitSetMediaKeys?(keys: WebKitMediaKeys): void;
}

declare global {
	interface Window {
		WebKitMediaKeys?: WebKitMediaKeysConstructor;
	}
}

function savedVolume() {
	try {
		const value = Number(localStorage.getItem("ssc:volume") ?? 50);
		if (Number.isFinite(value) && value >= 0 && value <= 100) return value;
	} catch { /* Storage is optional. */ }
	return 50;
}

// Each song that loads uses one of the few licenses Spotify allows. A single
// skip loads at once. Skips in quick succession wait, so the songs passed over
// don't ask for one.
const QUICK_SKIP_MS = 1000;
const SKIP_PAUSE_MS = 500;
// The active Spotify song occupies one of the five slots.
const MAX_STREAMS = 5;
// A looked-up song keeps for a minute, or this long when its audio links say they last.
const LOOKUP_MS = 60_000;
const LONG_LOOKUP_MS = 10 * 60_000;
const SETTLED_MS = 5000;
// Listening this long counts as a play. Songs skipped sooner don't.
const PLAY_MS = 30_000;
interface LoadedSong {
	audio: WebKitAudio;
	sessions: Set<KeySession>;
	assets: Set<string>;
	source: number;
}

const SESSION_NOTICE = "Your Spotify session ended. Sign in again to continue.";

const canFairPlay = () => typeof window !== "undefined" && !!window.WebKitMediaKeys;
/** Spotify songs need copy protection: Apple's on a Mac, Widevine on Windows. Without it there's no point asking for them. */
const canUnlock = () => canFairPlay() || (!mac && hasWidevine());

class Player {
	now = $state<NowPlaying | null>(null);
	error = $state<string | null>(null);
	positionMs = $state(0);
	signedIn = $state(false);
	checkingSession = $state(true);
	#authGeneration = 0;
	sessionInterrupted = $state(false);
	buffering = $state(false);

	#queue = $state(new Queue());
	#cleared = $state<{ before: Queue; after: Queue; repeat: boolean } | null>(null);
	#resolving = $state(false);
	#parked = $state(false);
	#memory = new PlaybackMemory();
	#account: string | null = null;
	#privateQueue = false;
	repeat = $state(false);
	/** Set by the sleep timer: stop when this song ends instead of going on. */
	stopAfterSong = $state(false);
	#softness = 1;

	get queue() { return this.#queue; }
	get canUndoClear() { return this.#cleared?.after === this.#queue; }
	get parked() { return this.#parked; }
	get playlistUri() { return this.#queue.uri; }
	get shuffle() { return this.#queue.shuffled; }
	get index() { return this.#queue.current?.sourceIndex ?? -1; }
	get canNext() { return this.#beside(1) >= 0; }
	get canSkip() { return !this.#looping && (this.canNext || this.#canContinue); }
	get canGoBack() { return !this.#looping && this.canPrevious; }
	get #looping() { return this.repeat && this.#queue.items.length < 2; }
	get #canContinue() {
		const track = this.#queue.current?.track;
		return preferences.values.autoplay && this.signedIn && !this.sessionInterrupted
			&& !!track?.artist && !isLocal(track.uri) && !episode(track.uri);
	}
	get canPrevious() { return this.#beside(-1) >= 0; }

	// Wait for the confirmed profile. Do not overwrite a selection the user
	// made while the profile was loading, or start playback just by launching.
	connectAccount(account: string) {
		if (!account || !this.signedIn) return;
		this.sessionInterrupted = false;
		if (this.#account === account) return;
		if (this.#account) this.#resetPlayback();
		this.#account = account;
		const resume = wasPlaying();
		if (!preferences.values.rememberQueue || preferences.privateSession) return;
		if (this.#queue.current) {
			this.checkpoint();
			return;
		}
		const saved = this.#memory.load(account);
		if (!saved) return;
		this.#queue = saved.queue;
		this.#track = saved.queue.current.track;
		this.#parked = true;
		this.repeat = saved.repeat;
		this.positionMs = saved.positionMs;
		this.#publish(false);
		if (resume) void this.#playCurrent();
	}

	updateHistorySettings() {
		if (!preferences.values.rememberQueue) this.#memory.clear();
		if (preferences.privateSession) this.#privateQueue = true;
		else this.checkpoint();
	}

	#save(flush = false) {
		if (!this.#account || this.#privateQueue || !preferences.values.rememberQueue ||
			preferences.privateSession || !this.#track || isLocal(this.#track.uri) ||
			this.#queue.current?.track !== this.#track) return;
		this.#memory.save(this.#account, {
			queue: this.#queue, repeat: this.repeat, positionMs: this.positionMs,
		}, flush);
	}

	// Read the actual playhead on pause/quit, not the last whole-second
	// slider value. During a pending seek the saved position is authoritative.
	checkpoint(stop = false) {
		const audio = this.#audio;
		if (stop) {
			this.#stopFade();
			audio?.pause();
		}
		if (audio && !this.#parked && !this.#resolving && !this.#restoreSeek && !this.#failed &&
			!audio.seeking && audio.readyState > 0 && Number.isFinite(audio.currentTime)) {
			this.positionMs = Math.round(audio.currentTime * 1000);
		}
		this.#save(true);
	}

	/** Saves the place before Marble restarts itself. If music was playing, it carries on afterwards. */
	prepareRestart() {
		const playing = this.now?.playing || this.buffering;
		this.checkpoint(true);
		if (playing) keepPlaying();
	}

	#onHide = () => this.checkpoint();
	#onQuit = () => {
		this.#connect.update(false, null);
		this.checkpoint(true);
		this.#resetPlayback();
	};

	#beside(direction: -1 | 1) { return this.#queue.adjacent(direction, this.repeat, (track) => blocks.has(track)); }
	adjacent(direction: -1 | 1) {
		return this.#queue.items[this.#beside(direction)]?.track;
	}

	#audio?: WebKitAudio;
	#stream?: WebKitAudio;
	#local?: LocalAudio;
	#shaped?: StreamAudio;
	#outgoing?: LocalAudio;
	#slowUntil = 0;

	#quality(): Quality {
		const { quality, autoQuality } = preferences.values;
		if (autoQuality && performance.now() < this.#slowUntil) return "Low";
		return quality;
	}

	#stall = () => {
		if (this.#audio === this.#stream && this.positionMs > 0 && !this.#audio?.seeking && !this.#audio?.paused) {
			this.#slowUntil = performance.now() + 120_000;
		}
	};

	applyAudioSettings() {
		const { level, mono, normalize } = preferences.values;
		const gain = { Quiet: 0.6, Normal: 1, Loud: 1.25 }[level];
		const volume = Math.min(1, this.#volume / 100 * gain) * this.#softness;
		if (this.#audio) this.#audio.volume = volume;
		if (this.#outgoing) this.#outgoing.audio.volume = volume;
		const settings = { mono, normalize, sound: preferences.sound };
		this.#local?.update(settings);
		this.#shapeStream(settings);
	}

	/** Spotify songs and podcasts play untouched until a sound setting is first used. */
	#shapeStream(settings: Parameters<StreamAudio["update"]>[0]) {
		const { mono, normalize, sound } = settings;
		const wanted = mono || normalize || sound.boost !== 0 || sound.bands.some((level) => level !== 0);
		if (!this.#stream || !shapesStreams() || (!wanted && !this.#shaped)) return;
		try {
			this.#shaped ??= new StreamAudio();
			this.#shaped.connect(this.#stream);
			this.#shaped.update(settings);
		} catch {
			// The song still plays, only without the sound settings.
		}
	}

	/** Turns playback down without touching the volume you chose. 1 is normal. */
	soften(level: number) {
		if (level === this.#softness) return;
		this.#softness = level;
		this.applyAudioSettings();
	}

	pause() {
		// Autoplay may be looking for another song. Its answer no longer counts.
		if (this.#continuing) this.#request++;
		if (this.now?.playing || this.buffering || this.autoResume) this.send({ action: "toggle" });
	}

	#stopFade() {
		this.#outgoing?.close();
		this.#outgoing = undefined;
	}

	#closeLocal() {
		this.#stopFade();
		if (this.#local) {
			this.#listen(this.#local.audio, false);
			this.#local.close();
			this.#local = undefined;
			this.#audio = this.#stream;
			if (this.#stream) this.#listen(this.#stream, true);
		}
	}

	#track?: Track;
	#request = 0;
	#source = 0;
	#sources = 0;
	#recent = new Map<string, LoadedSong>();
	#playedStream = false;
	#counted = 0;
	#sessions = new Set<KeySession>();
	#sessionAssets = new Set<string>();
	#failed = $state(false);
	#retryAt = 0;
	// A refusal without Retry-After needs an explicit Play until an unlock succeeds.
	#estimated = $state(false);
	#interruptedSong?: { uri: string; positionMs: number };
	#lastSkip = -Infinity;
	#remainingWait = $state(0);
	#waiting = $state<"auto" | "paused" | null>(null);
	#automaticAttempts = 0;
	#pausedByUser = false;
	// The song asked for its license while paused. WebKit only asks once per load.
	#missedKey = false;
	#restoreSeek = false;

	get retrySeconds() { return this.#waiting ? this.#remainingWait : 0; }
	get readyToTry() { return this.#estimated && this.#waiting === "paused" && !this.#remainingWait; }
	get autoResume() { return this.#waiting === "auto"; }

	// Rust enforces the wait, even across restarts. Check it here too, before
	// changing the queue or pausing a loaded song.
	#rememberLimit(error: unknown) {
		const reason = toAppError(error);
		if (reason.kind !== "playback_limited") return;
		const { seconds, estimated } = reason.message;
		const deadline = Date.now() + seconds * 1000;
		if (estimated && !this.#estimated && Date.now() < this.#retryAt) return;
		if (deadline >= this.#retryAt || (this.#estimated && !estimated)) {
			this.#retryAt = deadline;
			this.#estimated = estimated;
		}
		this.#updateWait();
	}

	#updateWait() {
		this.#remainingWait = Math.max(0, Math.ceil((this.#retryAt - Date.now()) / 1000));
	}

	// Only an interrupted foreground request arms playback. A speculative
	// lookup can extend the cooldown without starting a song on its own.
	#requestFailed(error: unknown, prefix = "") {
		if (this.#failed) return;
		const reason = toAppError(error);
		if (reason.kind === "session_ended") {
			this.#interruptSession(true);
			return;
		}
		if (reason.kind !== "playback_limited") {
			this.#fail(prefix + errorText(error));
			return;
		}
		this.#rememberLimit(error);
		if (this.#sessions.size) this.checkpoint();
		if (this.#estimated && this.#track) {
			this.#interruptedSong = { uri: this.#track.uri, positionMs: this.positionMs };
		}
		// Without a wait from Spotify, each press of Play is worth one try, once Marble's own wait is over.
		this.#waiting = this.#estimated || this.#pausedByUser || this.#automaticAttempts >= 3 ? "paused" : "auto";
		const message = this.#estimated ? ""
			: this.autoResume ? " Playback will resume automatically." : " Press Play after the wait.";
		this.#fail(errorText(error) + message);
	}

	#seekOnMetadata = () => {
		const audio = this.#audio;
		if (!this.#restoreSeek || !audio || this.#failed || this.#resolving) return;
		this.#restoreSeek = false;
		const seconds = this.positionMs / 1000;
		audio.currentTime = Number.isFinite(audio.duration) ? Math.min(seconds, audio.duration) : seconds;
	};

	#needsSignIn(track: Track) {
		// Podcasts come from their publisher, or from a download.
		return this.sessionInterrupted && !isLocal(track.uri) && !episode(track.uri);
	}

	#blocked(track: Track) {
		if (this.#needsSignIn(track)) {
			if (!this.signedIn) this.error = SESSION_NOTICE;
			return true;
		}
		if (this.#estimated || this.autoResume || isLocal(track.uri) || episode(track.uri) || this.#hasSong(track.uri) || Date.now() >= this.#retryAt) return false;
		if (!this.#failed && this.#track?.uri === track.uri && this.#audio?.src && !this.#audio.error) return false;
		this.error = errorText({ kind: "playback_limited", message: {
			seconds: Math.ceil((this.#retryAt - Date.now()) / 1000), estimated: false,
		} });
		return true;
	}
	#certificate?: Promise<number[]>;
	// The local HLS URL lasts 90s. Keep only four recent manifests, never audio or licenses.
	#prepared = new Map<string, { until: number; quality: Quality; result: ReturnType<typeof resolveMedia> }>();
	#nextPrepared = "";
	#linksLast = false;
	#continuing = false;
	#volume = $state(savedVolume());
	get volume() { return this.#volume; }
	#spotifyNow = $state<NowPlaying | null>(null);

	#getCertificate() {
		if (!this.#certificate) {
			const request = canFairPlay() ? fairplayCertificate() : widevineCertificate();
			this.#certificate = request;
			void request.catch((error) => {
				this.#rememberLimit(error);
				if (this.#certificate === request) this.#certificate = undefined;
			});
		}
		return this.#certificate;
	}

	// Share in-flight lookups and reuse recent manifests for quick skips back.
	#lookup(uri: string) {
		// Real time, because links keep running out while the computer sleeps.
		const now = Date.now();
		const quality = this.#quality();
		const cached = this.#prepared.get(uri);
		this.#prepared.delete(uri);
		if (cached && cached.quality === quality && cached.until > now) {
			this.#prepared.set(uri, cached);
			return { result: cached.result, prepared: true };
		}
		if (this.#prepared.size >= 4) this.#prepared.delete(this.#prepared.keys().next().value!);
		const result = resolveMedia(uri, quality);
		const entry = { until: now + LOOKUP_MS, quality, result };
		this.#prepared.set(uri, entry);
		void result.then(({ lastsMs }) => {
			this.#linksLast = !!lastsMs && lastsMs > LONG_LOOKUP_MS * 2;
			if (this.#linksLast) entry.until = now + LONG_LOOKUP_MS;
		}, (error) => {
			this.#rememberLimit(error);
			if (this.#prepared.get(uri)?.result === result) this.#prepared.delete(uri);
		});
		return { result, prepared: false };
	}

	prepare(track?: Track) {
		if (this.sessionInterrupted || this.#estimated || Date.now() < this.#retryAt || !canUnlock()) return;
		if (!preferences.values.preload || !track || !this.signedIn || this.#resolving || this.buffering) return;
		if (isLocal(track.uri) || episode(track.uri) || this.#track?.uri === track.uri || this.#hasSong(track.uri)) return;
		this.#lookup(track.uri);
	}

	#clearPrepared() {
		this.#prepared.clear();
		this.#nextPrepared = "";
		this.#certificate = undefined;
	}

	#newStream() {
		const audio = new Audio() as WebKitAudio;
		audio.preload = "auto";
		// Without this the browser hands over silence for a podcast.
		if (shapesStreams()) audio.crossOrigin = "anonymous";
		audio.addEventListener("webkitneedkey", (event) => {
			void this.#onNeedKey(audio, event as WebKitNeedKeyEvent);
		});
		this.#listen(audio, true);
		return audio;
	}

	#hasSong(uri: string) {
		const song = this.#recent.get(uri);
		return !!song && !song.audio.error && !!song.audio.src;
	}

	/** Whether a song can start without asking Spotify for anything. */
	#playable({ uri }: Track) {
		const loaded = this.#track?.uri === uri && !this.#failed && !this.#parked && !!this.#audio?.src && !this.#audio.error;
		return loaded || isLocal(uri) || episode(uri) || this.#hasSong(uri);
	}

	#release(uri: string) {
		const song = this.#recent.get(uri);
		if (!song) return;
		this.#recent.delete(uri);
		for (const session of song.sessions) closeSession(session);
		song.audio.removeAttribute("src");
		song.audio.load();
		this.#shaped?.release(song.audio);
	}

	#clearRecent() {
		for (const uri of this.#recent.keys()) this.#release(uri);
	}

	// Keep the original paused element and its live WebKit sessions together.
	// Inactive elements cannot advance the queue or change the playhead.
	#switchStream(uri?: string) {
		const stream = this.#stream;
		const current = this.#track?.uri;
		const back = uri && this.#hasSong(uri) ? this.#recent.get(uri) : undefined;
		if (uri) {
			if (back) this.#recent.delete(uri);
			else this.#release(uri);
		}
		const keep = stream && current && current !== uri && stream === this.#audio
			&& !isLocal(current) && !episode(current) && !this.#failed && !this.sessionInterrupted && !stream.error
			&& stream.readyState > 0 && this.#sessions.size > 0 && (stream.currentTime > 0 || this.#playedStream);
		if (keep) {
			this.#listen(stream, false);
			stream.pause();
			this.#release(current);
			this.#recent.set(current, {
				audio: stream, sessions: this.#sessions, assets: this.#sessionAssets, source: this.#source,
			});
			this.#sessions = new Set();
			this.#sessionAssets = new Set();
		} else if (stream && back) {
			this.#listen(stream, false);
			stream.pause();
			stream.removeAttribute("src");
			stream.load();
			this.#shaped?.release(stream);
		}
		this.#resetSessions();
		if (back) {
			this.#source = back.source;
			this.#sessions = back.sessions;
			this.#sessionAssets = back.assets;
			this.#audio = this.#stream = back.audio;
			this.#listen(back.audio, true);
			this.#playedStream = true;
		} else if (keep) {
			this.#audio = this.#stream = this.#newStream();
		}
		return !!back;
	}

	#connect = new ConnectReporter(connectUpdate);
	/** The paused song that was up when another app picked Marble. */
	#invited: Track | null = null;
	/** Another device is playing now, so Marble stays out of the way until it plays again. */
	#taken = false;
	#connectSeek = 0;
	#connectSeeking = false;
	#connectAudible: { audio: WebKitAudio; uri: string; source: number } | null = null;
	#connectPlaying = (event: Event) => {
		const audio = this.#audio;
		if (audio && event.target === audio && this.#track && !this.#resolving) {
			this.#connectAudible = { audio, uri: this.#track.uri, source: this.#source };
			this.#taken = false;
		}
	};
	#connectNotPlaying = (event: Event) => {
		if (event.target === this.#audio) this.#connectAudible = null;
	};
	#connectSeeked = () => {
		if (this.#connectSeeking) this.#connectSeek++;
		this.#connectSeeking = false;
		this.#sync();
	};
	#connectSeekingEvent = () => { this.#connectSeeking = true; };

	// Read audio rather than now/positionMs: the latter can show a parked
	// selection, an external device, or the requested (not completed) seek.
	updateConnect() {
		const enabled = preferences.values.showOnSpotify && !preferences.privateSession && this.signedIn;
		if (!enabled) { this.#connect.update(false, null); return; }
		const audio = this.#audio;
		const track = this.#track;
		const list = /^spotify:(playlist|album|artist):[a-zA-Z0-9]+$/.test(this.#queue.uri) ? this.#queue.uri : "";
		const options = { context: list, shuffle: this.shuffle, repeat: this.repeat };
		// A refused or parked song counts as paused, so Marble stays picked and Play there tries it again.
		const held = this.#invited === track || this.#connect.showing && !this.#taken;
		if (track?.uri.startsWith("spotify:track:") && track.durationMs && held && (this.#parked || this.#failed || this.#waiting)) {
			this.#connect.update(true, {
				uri: track.uri, source: this.#source, seek: this.#connectSeek, durationMs: track.durationMs,
				positionMs: Math.min(this.positionMs, track.durationMs), timestampMs: Date.now(), playing: false, invited: true, ...options,
			});
			return;
		}
		// The next song is on its way. Going quiet now would make other apps drop Marble.
		if (track && !this.#failed && !this.#waiting && !isLocal(track.uri)
			&& (this.#resolving || audio?.ended && this.canNext && preferences.values.autoAdvance && !this.stopAfterSong)) return;
		if (!audio || !track || !track.uri.startsWith("spotify:track:") || this.#parked || this.#resolving
			|| this.#failed || this.#waiting || audio.error || !audio.src) {
			this.#connect.update(true, null);
			return;
		}
		if (audio.seeking || this.#restoreSeek || audio.readyState === 0) return;
		const durationMs = Math.round(Number.isFinite(audio.duration) ? audio.duration * 1000 : track.durationMs);
		const positionMs = Math.round(audio.currentTime * 1000);
		this.#connect.update(true, {
			uri: track.uri, source: this.#source, seek: this.#connectSeek, positionMs: Math.min(positionMs, durationMs), ...options,
			durationMs, timestampMs: Date.now(), invited: this.#invited === track,
			playing: this.#connectAudible?.audio === audio && this.#connectAudible.uri === track.uri
				&& this.#connectAudible.source === this.#source
				&& !audio.paused && audio.readyState >= HTMLMediaElement.HAVE_FUTURE_DATA,
		});
	}

	connectLost() { this.#connect.lost(); }

	/** Another app picked Marble. A paused song here is shown there, ready to play. */
	invite() {
		if (!this.#track) return;
		this.#invited = this.#track;
		this.#taken = false;
		this.updateConnect();
	}

	pauseForConnect() {
		this.#invited = null;
		this.#taken = true;
		this.updateConnect();
		if (!preferences.values.showOnSpotify || preferences.privateSession || !this.signedIn
			|| !this.#track?.uri.startsWith("spotify:track:") || !this.#audio || this.#audio.paused) return;
		this.#pausedByUser = true;
		this.#audio.pause();
		this.#sync();
	}

	#listen(audio: WebKitAudio, active: boolean) {
		const listen = active ? "addEventListener" : "removeEventListener";
		audio[listen]("playing", this.#connectPlaying);
		for (const event of ["pause", "waiting", "ended", "error", "emptied"]) {
			audio[listen](event, this.#connectNotPlaying);
		}
		for (const event of ["timeupdate", "durationchange", "play", "playing", "waiting", "pause"]) {
			audio[listen](event, this.#sync);
		}
		audio[listen]("seeking", this.#connectSeekingEvent);
		audio[listen]("seeked", this.#connectSeeked);
		audio[listen]("ended", this.#ended);
		audio[listen]("loadedmetadata", this.#seekOnMetadata);
		audio[listen]("error", this.#onAudioError);
		audio[listen]("stalled", this.#stall);
	}

	/** Where the song is right now. `positionMs` only updates a few times a second. */
	playheadMs(): number | null {
		const audio = this.#audio;
		if (!this.#track || this.#parked || this.#waiting || !audio || audio.readyState === 0 || audio.seeking || this.#restoreSeek) return null;
		return audio.currentTime * 1000;
	}

	start() {
		if (typeof Audio === "undefined") return () => {};
		let live = true;
		this.#retryAt = 0;
		this.#estimated = false;
		this.#updateWait();
		this.#slowUntil = 0;
		this.#lastSkip = -Infinity;
		this.#stream = this.#audio = this.#newStream();
		this.applyAudioSettings();
		window.addEventListener?.("pagehide", this.#onQuit);
		window.addEventListener?.("ssc-quit", this.#onQuit);
		if (typeof document !== "undefined") document.addEventListener("visibilitychange", this.#onHide);
		this.checkingSession = true;
		let checking = false;
		const syncSpotify = async () => {
			this.#updateWait();
			if (checking) return;
			checking = true;
			const generation = this.#authGeneration;
			const current = () => live && generation === this.#authGeneration;
			try {
				const signedIn = await authStatus();
				if (!current()) return;
				if (!signedIn && this.signedIn) {
					this.#interruptSession();
					return;
				}
				if (signedIn && !this.signedIn) {
					this.signedIn = true;
					if (this.error === SESSION_NOTICE) this.error = null;
					// An account-bound queue stays parked until the profile is verified.
					if (!this.#account) this.sessionInterrupted = false;
				}
				if (signedIn && this.autoResume && Date.now() >= this.#retryAt && this.#track) {
					this.#automaticAttempts++;
					void this.#playCurrent();
				}
				if (!signedIn || this.#track) return;
				const now = await nowPlaying();
				if (!current() || this.#track) return;
				this.now = this.#spotifyNow = now;
			} catch (error) {
				if (current()) this.error = errorText(error);
			} finally {
				if (current()) this.checkingSession = false;
				checking = false;
			}
		};
		void syncSpotify();
		const syncInterval = window.setInterval(() => void syncSpotify(), 1000);
		return () => {
			this.checkpoint(true);
			live = false;
			window.removeEventListener?.("pagehide", this.#onQuit);
			window.removeEventListener?.("ssc-quit", this.#onQuit);
			if (typeof document !== "undefined") document.removeEventListener("visibilitychange", this.#onHide);
			window.clearInterval(syncInterval);
			this.#account = null;
			this.sessionInterrupted = false;
			this.signedIn = false;
			this.#resetPlayback();
			if (this.#stream) this.#listen(this.#stream, false);
			this.#shaped?.close();
			this.#shaped = undefined;
			this.#stream = undefined;
			this.#audio = undefined;
		};
	}

	// An involuntary session loss is not a logout. A song that's already unlocked
	// plays to its end. Otherwise it's parked where it was. `refused` means the
	// current song is the one that couldn't load.
	#interruptSession(refused = false) {
		if (this.sessionInterrupted && !this.signedIn && (!refused || this.#parked)) return;
		const audio = this.#stream;
		const unlocked = !refused && audio && audio === this.#audio && !this.#parked && !this.#failed
			&& !this.#resolving && !this.#waiting && !audio.error && audio.readyState > 0
			&& audio.currentTime > 0 && this.#sessions.size > 0;
		this.sessionInterrupted = true;
		this.#authGeneration++;
		this.signedIn = false;
		this.checkingSession = false;
		this.#waiting = null;
		this.#automaticAttempts = 0;
		this.#clearPrepared();
		this.#clearRecent();
		this.#spotifyNow = null;
		this.error = SESSION_NOTICE;
		if (unlocked) return;
		if (!this.#track || !isLocal(this.#track.uri)) {
			this.checkpoint();
			this.#request++;
			this.#parked = Boolean(this.#track);
			this.#failed = false;
			this.#resolving = false;
			this.buffering = false;
			this.#stream?.pause();
			this.#publish(false);
		}
		this.#resetSessions();
		this.#stream?.removeAttribute("src");
		this.#stream?.load();
	}

	signedOut() {
		this.sessionInterrupted = false;
		this.#account = null;
		this.#memory.clear();
		this.#authGeneration++;
		this.checkingSession = false;
		preferences.privateSession = false;
		this.signedIn = false;
		this.#resetPlayback();
	}

	#resetPlayback() {
		this.#connectAudible = null;
		this.#connect.update(false, null);
		this.stopAfterSong = false;
		this.#waiting = null;
		this.#privateQueue = false;
		this.#interruptedSong = undefined;
		this.error = null;
		this.#closeLocal();
		this.#request++;
		this.#resolving = false;
		this.#clearPrepared();
		this.#clearRecent();
		this.#resetSessions();
		this.#track = undefined;
		this.#queue = new Queue();
		this.#cleared = null;
		this.#parked = false;
		this.#failed = false;
		this.repeat = false;
		this.now = this.#spotifyNow = null;
		this.buffering = false;
		this.positionMs = 0;
		this.#audio?.pause();
		this.#audio?.removeAttribute("src");
		this.#audio?.load();
	}

	play(track: Track) {
		return this.playList("", [track], 0);
	}

	playList(uri: string, tracks: Track[], start?: number, playlist: Playlist | null = null) {
		const index = start ?? Math.max(0, tracks.findIndex((track) => !blocks.has(track)));
		if (!tracks[index] || this.#blocked(tracks[index])) return;
		this.#privateQueue = preferences.privateSession;
		this.#queue = Queue.from(tracks, index, uri, playlist);
		this.#cleared = null;
		this.repeat = false;
		this.stopAfterSong = false;
		const direction = start === undefined ? 1 : 0;
		// Selecting another song during an undated refusal should be as cheap as
		// skipping. Play on the selected song starts it once the wait is over.
		if (this.#estimated && Date.now() < this.#retryAt && tracks[index].uri !== this.#track?.uri) {
			return this.#navigate(direction, false);
		}
		return this.#playCurrent(direction);
	}

	/** Plays what another device picked, from the same place in the song. */
	playFrom({ uri, tracks, index, playlist, positionMs, paused, shuffle, repeat }: {
		uri: string; tracks: Track[]; index: number; playlist: Playlist | null;
		positionMs: number; paused: boolean; shuffle: boolean; repeat: boolean;
	}) {
		const track = tracks[index];
		if (!track || this.#blocked(track)) return;
		const audio = this.#audio;
		// Loading a song again uses up an unlock, so one that's already here only moves.
		const loaded = this.#track?.uri === track.uri && !this.#parked && !this.#failed && !this.#resolving
			&& !this.#waiting && !!audio?.src && !audio.error && audio.readyState > 0;
		this.#privateQueue = preferences.privateSession;
		this.#queue = Queue.from(tracks, index, uri, playlist);
		if (shuffle) this.#queue = this.#queue.toggleShuffle();
		this.#cleared = null;
		this.#nextPrepared = "";
		this.repeat = repeat;
		this.stopAfterSong = false;
		if (loaded) {
			this.#track = track;
			this.send({ action: "seek", value: positionMs });
			if (paused !== (audio.paused || !!audio.ended)) this.send({ action: "toggle" });
			else this.#sync();
			if (paused) this.invite();
			return;
		}
		// Shown on the other device at once, while the song loads.
		this.#invited = track;
		this.#taken = false;
		// As with songs picked here, only Play lines a song up during an undated refusal.
		const waiting = !paused && this.#estimated && Date.now() < this.#retryAt
			&& track.uri !== this.#track?.uri && !this.#hasSong(track.uri);
		if (waiting) this.#waiting = "paused";
		if (paused || waiting || positionMs > 0) this.#park(track, positionMs);
		if (!paused && !waiting) return this.#playCurrent();
	}

	enqueue(track: Track, next = false) {
		const empty = !this.#queue.current;
		if (empty || preferences.privateSession) this.#privateQueue = preferences.privateSession;
		this.#queue = this.#queue.add([track], next);
		// Queuing a song never starts a stream. Play is an explicit action.
		if (empty) {
			this.#track = track;
			this.positionMs = 0;
			this.#parked = true;
			this.#publish(false);
		}
		this.#nextPrepared = "";
		this.#save(true);
	}

	moveQueued(from: number, to: number) {
		this.#queue = this.#queue.move(from, to);
		this.#nextPrepared = "";
		this.#save(true);
	}

	removeQueued(at: number) {
		this.#queue = this.#queue.remove(at);
		this.#nextPrepared = "";
		this.#save(true);
	}

	clearUpcoming() {
		if (!this.#queue.remaining) return;
		const before = this.#queue;
		this.#queue = before.clearUpcoming();
		this.#cleared = { before, after: this.#queue, repeat: this.repeat };
		this.#nextPrepared = "";
		this.repeat = false;
		this.#sync();
		this.#save(true);
	}

	undoClear() {
		if (!this.#cleared || !this.canUndoClear) return;
		this.#queue = this.#cleared.before;
		this.repeat = this.#cleared.repeat;
		this.#cleared = null;
		this.#sync();
		this.#save(true);
	}

	jumpTo(at: number) {
		const selected = this.#queue.items[at];
		if (!selected || this.#blocked(selected.track)) return;
		if (at === this.#queue.cursor) return this.send({ action: "toggle" });
		this.#queue = this.#queue.at(at);
		return this.#navigate(0, false);
	}

	/** The current song and what follows it, for another device. */
	get upcoming() { return this.#queue.current ? this.#queue.items.slice(this.#queue.cursor, this.#queue.cursor + 100).filter(({ track }, i) => !i || !blocks.has(track)).map((item) => item.track.uri) : []; }

	/** Carries on from where another device got to. */
	takeOver(uri: string, positionMs: number) {
		const { items, cursor } = this.#queue;
		const at = items.findIndex((item, i) => i >= cursor && item.track.uri === uri);
		if (at < 0 || this.now?.playing) return;
		if (at !== cursor) {
			this.#queue = this.#queue.at(at);
			this.#park(items[at].track, positionMs);
		} else this.send({ action: "seek", value: positionMs });
		this.send({ action: "toggle" });
	}

	toggleRepeat() {
		if (!this.#queue.current) return;
		this.repeat = !this.repeat;
		this.#sync();
		this.#save(true);
	}

	toggleShuffle() {
		this.#queue = this.#queue.toggleShuffle();
		this.#nextPrepared = "";
		this.#sync();
		this.#save(true);
	}

	step(direction: -1 | 1, skipped = true) {
		const next = this.adjacent(direction);
		if (!next || this.#blocked(next)) return;
		this.#queue = this.#queue.at(this.#beside(direction));
		const now = performance.now();
		const quick = skipped && now - this.#lastSkip < QUICK_SKIP_MS;
		if (skipped) this.#lastSkip = now;
		return this.#navigate(direction, quick);
	}

	#navigate(direction: -1 | 0 | 1, quick: boolean) {
		const track = this.#queue.current.track;
		if (!this.#estimated || Date.now() >= this.#retryAt || this.#playable(track)) {
			return this.#playCurrent(direction, undefined, 0, quick);
		}

		// During the wait a skip only selects a song. Play lines it up.
		this.#waiting = "paused";
		this.#park(track, this.#interruptedSong?.uri === track.uri ? this.#interruptedSong.positionMs : 0);
	}

	/** Shows a song, paused, without loading it. */
	#park(track: Track, positionMs: number) {
		this.#request++;
		this.#resolving = true;
		this.#closeLocal();
		this.#switchStream();
		this.#stream?.pause();
		if (this.#stream?.src) {
			this.#stream.removeAttribute("src");
			this.#stream.load();
		}
		this.#track = track;
		this.positionMs = positionMs;
		this.#parked = true;
		this.#failed = false;
		this.#resolving = false;
		this.buffering = false;
		this.error = null;
		this.#publish(false);
	}

	#ended = () => {
		this.#sync();
		if (this.#resolving || this.#failed || !this.#audio?.ended) return;
		if (this.stopAfterSong) {
			this.stopAfterSong = false;
			return;
		}
		const next = this.adjacent(1);
		if (next && this.#needsSignIn(next)) {
			if (!preferences.values.autoAdvance) return;
			// Do not associate the finished song's stream with the parked selection.
			this.#resetSessions();
			this.#queue = this.#queue.at(this.#beside(1));
			this.#track = next;
			this.positionMs = 0;
			this.#parked = true;
			this.#publish(false);
			return;
		}
		if (this.canNext) {
			if (preferences.values.autoAdvance) void this.step(1, false);
		} else if (this.#canContinue) {
			void this.#continueArtist(false);
		}
	};

	skip() {
		if (!this.canSkip) return;
		return this.canNext ? this.step(1) : this.#continueArtist(true);
	}

	// Add more songs by the same artist and play the first. The song that's on keeps playing meanwhile.
	async #continueArtist(skipped: boolean) {
		const artist = this.#queue.current?.track.artist.split(", ")[0]?.trim();
		if (!artist || this.#continuing) return;
		const queue = this.#queue;
		const request = this.#request;
		this.#continuing = true;
		try {
			const { songs: found } = await search(artist);
			// Anything the user did in the meantime wins.
			if (request !== this.#request || queue !== this.#queue || !this.#canContinue || (!skipped && !this.#audio?.ended)) return;
			const seen = new Set(this.#queue.items.map(({ track }) => track.uri));
			const next = found.filter(t => !seen.has(t.uri) && !blocks.has(t) && t.artist.split(", ").includes(artist)
				&& !(preferences.values.hideExplicitSearch && t.explicit));
			if (!next.length) {
				if (skipped) this.error = `Couldn’t find another song by ${artist}.`;
				return;
			}
			this.#queue = this.#queue.add(next);
			void this.step(1, false);
		} catch (error) {
			if (request === this.#request) this.error = errorText(error);
		} finally {
			this.#continuing = false;
		}
	}

	async #playFile(track: Track, fade: number) {
		if (fade && this.#local) {
			this.#stopFade();
			const previous = this.#local;
			this.#outgoing = previous;
			this.#listen(previous.audio, false);
			previous.fadeOut(fade);
			setTimeout(() => {
				if (this.#outgoing === previous) this.#stopFade();
			}, fade * 1000);
		} else {
			this.#closeLocal();
			if (this.#stream) this.#listen(this.#stream, false);
			this.#stream?.pause();
			this.#stream?.removeAttribute("src");
			this.#stream?.load();
		}
		this.#track = track;
		const audio = new Audio();
		this.#audio = audio;
		const local = this.#local = new LocalAudio(audio);
		this.#listen(audio, true);
		this.applyAudioSettings();
		this.positionMs = 0;
		if (inFolder(track.uri)) {
			this.#publish(false);
			const address = await songAddress(track.uri);
			// Another song was picked while this one was read.
			if (this.#local !== local) return URL.revokeObjectURL(address);
			local.open(address);
		} else audio.src = track.uri;
		this.#resolving = false;
		this.#publish(false);
		if (fade) local.fadeIn(fade);
		await audio.play();
	}

	// Direct selections report the error. Queue navigation skips only confirmed
	// unavailable tracks, with at most one pass even when repeat is enabled.
	async #playCurrent(direction: -1 | 0 | 1 = 0, remaining = this.#queue.items.length - 1, fade = 0, quick = false): Promise<void> {
		const track = this.#queue.current?.track;
		if (!track || this.#needsSignIn(track)) return;
		if (this.#estimated && Date.now() < this.#retryAt && !this.#playable(track)) {
			// Nothing is asked for yet. The song starts once, when the wait is over.
			if (this.#track?.uri !== track.uri) this.#park(track, 0);
			this.#automaticAttempts = 0;
			this.#waiting = "auto";
			this.error = null;
			this.#updateWait();
			this.#publish(false);
			return;
		}
		const restoring = (this.#parked || this.#waiting !== null) && this.#track?.uri === track.uri;
		this.#parked = false;
		if (!restoring) this.#automaticAttempts = 0;
		// Picking a different song during the countdown replaces the pending
		// selection. It must not make another request or inherit the old seek.
		if (this.autoResume && !this.#estimated && Date.now() < this.#retryAt && !isLocal(track.uri) && !episode(track.uri) && !this.#hasSong(track.uri)) {
			this.#track = track;
			if (!restoring) this.positionMs = 0;
			this.#publish(false);
			return;
		}
		this.#waiting = null;
		this.#pausedByUser = false;
		this.#missedKey = false;
		if (!restoring && this.#track?.uri === track.uri && !this.#failed && !this.#audio?.error) {
			if (this.#resolving) return;
			const audio = this.#audio;
			if (audio?.src) {
				this.error = null;
				if (audio.readyState > 0) audio.currentTime = 0;
				if (audio.paused || audio.ended) this.send({ action: "toggle" });
				this.#sync();
				return;
			}
		}
		this.#nextPrepared = "";
		const request = ++this.#request;
		this.error = null;
		try {
			if (!this.#audio) throw new Error("The audio player is not ready.");
			this.#resolving = true;
			if (isLocal(track.uri)) {
				this.#switchStream();
				this.#failed = false;
				await this.#playFile(track, fade);
				return;
			}
			this.#closeLocal();
			const reused = this.#switchStream(track.uri);
			this.#failed = false;
			this.applyAudioSettings();
			if (reused) {
				this.#track = track;
				if (!restoring) this.positionMs = 0;
				this.#audio.currentTime = this.positionMs / 1000;
				this.#resolving = false;
				this.#publish(false);
				await this.#audio.play();
				if (request === this.#request && !this.#failed) this.#played(track);
				return;
			}
			this.#audio.pause();
			if (this.#audio.src || this.#audio.error) {
				this.#audio.removeAttribute("src");
				this.#audio.load();
			}
			this.#track = track;
			if (!restoring) this.positionMs = 0;
			this.#restoreSeek = this.positionMs > 0;
			this.buffering = true;
			this.#publish(false);
			if (quick) {
				await new Promise((done) => setTimeout(done, SKIP_PAUSE_MS));
				if (request !== this.#request) return;
			}
			if (episode(track.uri)) {
				const url = await resolveEpisode(track);
				if (request !== this.#request) return;
				this.#resolving = false;
				this.#audio.src = url;
				this.#publish(false);
				await this.#audio.play();
				if (request === this.#request && !this.#failed) this.#played(track);
				return;
			}
			if (!canUnlock()) {
				throw new Error(mac
					? "This Mac can’t play Spotify’s protected songs."
					: "Spotify songs need Widevine, which this PC doesn’t have. Podcasts and your own files still play.");
			}
			const started = performance.now();
			void this.#getCertificate();
			const { result, prepared } = this.#lookup(track.uri);
			const media = await result;
			const resolved = performance.now();
			if (request !== this.#request) return;
			const audio = this.#audio;
			const keys = media.segments ? await widevineKeys(audio, () => this.#getCertificate()) : null;
			if (request !== this.#request) return;
			this.#resolving = false;
			// Setting src starts native HLS loading. play() can begin as soon as WebKit is ready.
			// Reserve the fifth slot only once a new stream is ready to load.
			if (this.#recent.size >= MAX_STREAMS) {
				const oldest = this.#recent.keys().next().value;
				if (oldest !== undefined) this.#release(oldest);
			}
			if (keys) this.#openWidevine(audio, keys, media.segments!);
			else audio.src = media.playlistUrl!;
			this.#publish(false);
			await audio.play();
			if (request === this.#request && !this.#failed) {
				this.#played(track);
				if (import.meta.env?.DEV && import.meta.env.MODE !== "test") {
					console.debug("Marble playback startup", {
						prepared,
						lookupMs: Math.round(resolved - started),
						webKitMs: Math.round(performance.now() - resolved),
					});
				}
			}
		} catch (error) {
			if (request !== this.#request) return;
			const skip = this.#resolving && !episode(track.uri) && direction !== 0 && remaining > 0
				&& (direction === 1 ? this.canNext : this.canPrevious)
				&& toAppError(error).kind === "track_unavailable";
			this.#resolving = false;
			if (skip) {
				this.#queue = this.#queue.at(this.#beside(direction));
				return this.#playCurrent(direction, remaining - 1);
			}
			if (!this.#failed && !(error instanceof DOMException && error.name === "AbortError")) {
				this.#requestFailed(error);
			}
			this.#sync();
		}
	}

	#played(track: Track) {
		this.#playedStream = true;
		if (preferences.values.saveRecents && !preferences.privateSession) {
			recents.add(track, this.index >= 0 ? this.#queue.playlist : null);
		}
	}

	// Once per song, towards the playlists on Home. Songs added by hand don't belong to the playlist.
	#countPlay() {
		if (this.#counted === this.#request || this.positionMs < Math.min(PLAY_MS, (this.#track?.durationMs || Infinity) / 2)) return;
		this.#counted = this.#request;
		if (preferences.values.saveRecents && !preferences.privateSession && this.index >= 0) playlistPlays.add(this.#queue.uri);
	}

	/** Set in the lyrics window, which only shows what the main window plays. */
	remote?: (action: PlayerAction) => void;

	send(action: PlayerAction) {
		if (this.remote) return this.remote(action);
		const audio = this.#audio;
		if (!audio || !this.#track) return;
		if (action.action === "toggle") {
			if (this.#waiting) {
				this.#automaticAttempts = 0;
				if (this.autoResume) {
					this.#waiting = "paused";
					this.error = null;
				} else if (Date.now() < this.#retryAt) {
					this.#waiting = "auto";
				} else void this.#playCurrent();
				return;
			}
			this.#stopFade();
			if (this.#resolving) {
				this.#request++;
				this.#resolving = false;
				this.#failed = true;
				this.#sync();
			} else if (this.#parked || this.#failed || audio.error) {
				if (!this.#blocked(this.#track)) void this.#playCurrent();
			} else if (audio.paused || audio.ended) {
				this.#pausedByUser = false;
				if (this.#missedKey) {
					this.#parked = true;
					void this.#playCurrent();
					return;
				}
				void audio.play().catch((error: unknown) => (this.error = errorText(error)));
			} else {
				this.#pausedByUser = true;
				audio.pause();
			}
		} else if (action.action === "seek" && action.value !== undefined) {
			if (this.#parked || this.#waiting || this.#restoreSeek) {
				this.positionMs = Math.max(0, action.value);
				this.#publish(false);
			} else {
				audio.currentTime = Math.max(0, action.value / 1000);
				this.positionMs = Math.max(0, Math.round(action.value));
			}
			if (this.#estimated && this.#waiting) this.#interruptedSong = { uri: this.#track.uri, positionMs: this.positionMs };
			this.#save(true);
		} else if (action.action === "volume" && action.value !== undefined) {
			this.#volume = Math.max(0, Math.min(100, action.value));
			try { localStorage.setItem("ssc:volume", String(this.#volume)); } catch { /* Session only. */ }
			this.applyAudioSettings();
			this.#sync();
		}
	}

	#sync = () => {
		if (this.#resolving) return;
		if (this.#parked) {
			this.#publish(false);
			return;
		}
		if (!this.#failed && !this.#restoreSeek) this.positionMs = Math.round((this.#audio?.currentTime ?? 0) * 1000);
		const audio = this.#audio;
		if (this.#local && this.#track && audio && Number.isFinite(audio.duration)) {
			this.#track.durationMs = Math.round(audio.duration * 1000);
		}
		const active = Boolean(audio && !this.#failed && !audio.error && !audio.paused && !audio.ended);
		this.buffering = active && audio!.readyState < HTMLMediaElement.HAVE_FUTURE_DATA;
		this.#publish(active && !this.buffering);
		if (active && !this.buffering) this.#countPlay();

		if (!audio || !active || this.buffering || !this.canNext || audio.seeking || this.stopAfterSong) return;
		const remaining = audio.duration - audio.currentTime;
		if (this.#local) {
			const next = this.adjacent(1);
			if (preferences.values.crossfade && preferences.values.autoAdvance && !this.#outgoing
				&& remaining > 0 && remaining <= 3 && audio.duration > 6
				&& isLocal(next?.uri) && next?.uri !== this.#track?.uri) {
				this.#queue = this.#queue.at(this.#beside(1));
				void this.#playCurrent(1, this.#queue.items.length - 1, remaining);
			}
			return;
		}
		// Look the next song up early if that keeps, and check it's still there in the last five seconds.
		const ending = remaining > 0 && remaining <= 5;
		const early = this.#linksLast && remaining > 0 && audio.currentTime * 1000 >= SETTLED_MS;
		if (!preferences.values.autoAdvance || !preferences.values.preload || !(ending || early)) {
			this.#nextPrepared = "";
			return;
		}
		const next = this.adjacent(1);
		const wanted = next && (ending ? "end " : "early ") + next.uri;
		if (next && wanted && this.#nextPrepared !== wanted) {
			this.#nextPrepared = wanted;
			this.prepare(next);
		}
	};

	#publish(playing: boolean) {
		this.updateConnect();
		if (!this.#track) {
			this.now = this.#spotifyNow;
			return;
		}
		this.now = {
			track: this.#track,
			playing,
			positionMs: this.positionMs,
			volume: this.#volume,
			shuffle: this.shuffle,
			repeat: this.repeat,
		};
		this.#save(!playing);
	}

	#resetSessions() {
		this.#playedStream = false;
		this.#restoreSeek = false;
		this.#source = ++this.#sources;
		for (const session of this.#sessions) closeSession(session);
		this.#sessions.clear();
		this.#sessionAssets.clear();
	}

	#fail(message: string) {
		if (this.#failed) return;
		this.#failed = true;
		if (this.#track) this.#prepared.delete(this.#track.uri);
		this.error = message;
		this.#stopFade();
		this.#audio?.pause();
		this.#resetSessions();
		this.#sync();
	}

	#onAudioError = () => {
		if (this.#resolving || (this.sessionInterrupted && this.#parked)) return;
		const code = this.#audio?.error?.code;
		if (code && episode(this.#track?.uri)) {
			this.#fail("The publisher’s audio couldn’t play. Open the episode in Spotify instead.");
		} else if (code === 3 && this.#sessions.size && !this.positionMs) {
			this.#fail("WebKit could not decode the protected audio during FairPlay startup (media error 3).");
		} else if (code === 2 || code === 4) {
			this.#fail(code === 2 ? "The internet connection dropped. Press Play to carry on from here."
				: "This song’s audio couldn’t load. Press Play to try again.");
			// Play picks it up where it stopped.
			this.#parked = true;
		} else if (code) {
			this.#fail(`Audio playback failed (media error ${code}).`);
		}
	};

	// A parked queue, a speculative lookup or a canceled selection cannot
	// start protected playback. Ignore stale events during any cooldown.
	#inactive(audio: WebKitAudio) {
		return !this.#track || this.sessionInterrupted || this.#parked || this.#failed || this.#resolving ||
			audio !== this.#audio || this.#waiting !== null || this.#pausedByUser ||
			(!this.#estimated && Date.now() < this.#retryAt);
	}

	#skipKey(audio: WebKitAudio) {
		if (!this.#inactive(audio)) return false;
		if (audio === this.#audio && this.#pausedByUser) this.#missedKey = true;
		return true;
	}

	// Passes the browser's request for a key to Spotify, and the answer back.
	#answer(audio: WebKitAudio, session: KeySession, event: string, license: typeof fairplayLicense, name: string) {
		const source = this.#source;
		// WebKit can deliver the same message after update() returns. Keep
		// a short per-session deduplication window only for successful sends.
		const pending = new Set<Uint8Array>();
		session.addEventListener(event, async (message) => {
			if (source !== this.#source || this.#skipKey(audio)) return;
			const challenge = new Uint8Array((message as KeyMessageEvent).message);
			for (const sent of pending) {
				if (sent.length === challenge.length && sent.every((value, i) => value === challenge[i])) return;
			}
			pending.add(challenge);
			let applied = false;
			try {
				const key = new Uint8Array(await license(challenge));
				if (source !== this.#source) return;
				if (!key.length) throw new Error("Spotify returned an empty license.");
				await session.update(key);
				applied = true;
				if (this.#estimated) {
					this.#estimated = false;
					this.#retryAt = 0;
					this.#interruptedSong = undefined;
				}
			} catch (error) {
				this.#rememberLimit(error);
				if (source !== this.#source) return;
				this.#requestFailed(error, `${name} license failed — `);
			} finally {
				if (applied) setTimeout(() => pending.delete(challenge), 2000);
				else pending.delete(challenge);
			}
		});
	}

	#openWidevine(audio: WebKitAudio, keys: MediaKeys, segments: Segments) {
		const source = this.#source;
		const session = keys.createSession();
		this.#sessions.add(session);
		this.#answer(audio, session, "message", widevineLicense, "Widevine");
		feed(audio, segments);
		const pssh = Uint8Array.from(atob(segments.pssh), (letter) => letter.charCodeAt(0));
		void session.generateRequest("cenc", pssh).catch((error) => {
			if (source === this.#source) this.#requestFailed(error);
		});
	}

	async #onNeedKey(audio: WebKitAudio, event: WebKitNeedKeyEvent) {
		if (episode(this.#track?.uri) || this.#skipKey(audio)) return;
		const source = this.#source;
		try {
			const init = new Uint8Array(event.initData);
			const view = new DataView(init.buffer, init.byteOffset, init.byteLength);
			const uri =
				init.byteLength > 4 && view.getUint32(0, true) + 4 === init.byteLength
					? new TextDecoder("utf-16le").decode(init.subarray(4))
					: "";
			const assetId = /^skd:\/\/([0-9a-fA-F]+)$/.exec(uri)?.[1];
			if (!assetId) throw new Error("The FairPlay request did not include a track key.");
			// WebKit can signal the same asset again while the first event is awaiting the certificate.
			if (this.#sessionAssets.has(assetId)) return;
			this.#sessionAssets.add(assetId);
			const certificate = new Uint8Array(await this.#getCertificate());
			if (source !== this.#source) return;
			const asset = new Uint8Array(assetId.length * 2);
			const assetView = new DataView(asset.buffer);
			for (let index = 0; index < assetId.length; index += 1) {
				assetView.setUint16(index * 2, assetId.charCodeAt(index), true);
			}
			const data = new Uint8Array(init.length + 4 + asset.length + 4 + certificate.length);
			const dataView = new DataView(data.buffer);
			let offset = 0;
			data.set(init, offset);
			offset += init.length;
			dataView.setUint32(offset, asset.length, true);
			offset += 4;
			data.set(asset, offset);
			offset += asset.length;
			dataView.setUint32(offset, certificate.length, true);
			offset += 4;
			data.set(certificate, offset);

			if (!audio.webkitKeys) {
				audio.webkitSetMediaKeys?.(new window.WebKitMediaKeys!("com.apple.fps.1_0"));
			}
			const session = audio.webkitKeys?.createSession("video/mp4", data);
			if (!session) throw new Error("WebKit could not create a FairPlay session.");
			this.#sessions.add(session);
			this.#answer(audio, session, "webkitkeymessage", fairplayLicense, "FairPlay");
			session.addEventListener("webkitkeyerror", () => {
				if (source === this.#source) this.#fail("WebKit could not use the FairPlay key for this track.");
			});
		} catch (error) {
			if (source === this.#source) this.#requestFailed(error);
		}
	}
}

export const player = new Player();
