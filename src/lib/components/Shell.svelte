<script lang="ts">
	import { onMount, untrack } from "svelte";
	import { prefersReducedMotion } from "svelte/motion";
	import { slide } from "svelte/transition";
	import { afterNavigate, onNavigate } from "$app/navigation";
	import { toast } from "svelte-sonner";
	import PlayerBar from "$lib/components/PlayerBar.svelte";
	import QuickFind from "$lib/components/QuickFind.svelte";
	import RightClick from "$lib/components/RightClick.svelte";
	import Stage from "$lib/components/Stage.svelte";
	import SidePanel from "$lib/components/SidePanel.svelte";
	import Sidebar from "$lib/components/Sidebar.svelte";
	import Stars from "$lib/components/Stars.svelte";
	import Ambience from "$lib/components/Ambience.svelte";
	import { page } from "$app/state";
	import TopBar from "$lib/components/TopBar.svelte";
	import PlaylistDialog from "$lib/components/PlaylistDialog.svelte";
	import CreditsDialog from "$lib/components/CreditsDialog.svelte";
	import EqualizerDialog from "$lib/components/EqualizerDialog.svelte";
	import WhatsNew from "$lib/components/WhatsNew.svelte";
	import { Toaster } from "$lib/components/ui/sonner";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { listen } from "@tauri-apps/api/event";
	import { coverColour } from "$lib/accent";
	import { album, artist, desktop, errorText, keepAwake, mac, menuBar, othersPlaying, songs } from "$lib/api";
	import { attention } from "$lib/attention.svelte";
	import { blocks } from "$lib/blocks.svelte";
	import { watchWindow } from "$lib/desktop";
	import { keepPlace } from "$lib/episodePlaces";
	import { effects } from "$lib/effects.svelte";
	import { warmLyrics } from "$lib/lyricsCache";
	import { bindMediaKeys } from "$lib/mediaKeys";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import { bindSaver } from "$lib/saver";
	import { screen } from "$lib/screen.svelte";
	import { shortcuts } from "$lib/shortcuts.svelte";
	import { StepAside } from "$lib/stepAside";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { dj } from "$lib/dj.svelte";
	import { downloads } from "$lib/downloads.svelte";
	import { themes } from "$lib/themes.svelte";
	import { ui } from "$lib/ui.svelte";
	import { updates } from "$lib/updates.svelte";
	import { applyZoom, bindZoom } from "$lib/zoom";
	import { selection, type ConnectCommand } from "$lib/connectCommands";
	import { playlistCache } from "$lib/playlistCache";
	import type { Track } from "$lib/types";

	let { children } = $props();
	let main = $state<HTMLElement>();
	const duration = $derived(prefersReducedMotion.current ? 0 : 220);

	onMount(() => player.start());
	onMount(() => void downloads.load());

	// Songs picked and buttons pressed in another Spotify app, while Marble is its device.
	let asked = 0;
	async function obey(command: ConnectCommand) {
		if (!preferences.values.showOnSpotify || preferences.privateSession || !player.signedIn) return;
		if (command.action === "here") player.invite();
		else if (command.action === "pause") player.pause();
		else if (command.action === "resume") {
			if (!player.now?.playing && !player.buffering && !player.autoResume) player.send({ action: "toggle" });
		} else if (command.action === "previous") {
			if (player.canGoBack) void player.step(-1);
		} else if (command.action === "seek") player.send({ action: "seek", value: command.positionMs });
		else if (command.action === "shuffle") {
			if (player.shuffle !== command.on) player.toggleShuffle();
		} else if (command.action === "repeat") {
			if (player.repeat !== command.on) player.toggleRepeat();
		} else if (command.action === "next") {
			const { items, cursor } = player.queue;
			const at = command.uri ? items.findIndex((item, i) => i > cursor && item.track.uri === command.uri) : -1;
			if (at > 0) void player.jumpTo(at);
			else if (player.canSkip) void player.skip();
		} else {
			// Songs take a moment to look up. A newer pick replaces one that's still loading.
			const mine = command.action === "play" ? ++asked : asked;
			try {
				if (command.action === "queue") {
					const [track] = await songs([command.uri]);
					if (track && mine === asked) queueNext(track);
					return;
				}
				const picked = await selection(command, {
					playlist: async (uri) => playlistCache.get(uri) ?? playlistCache.load(uri),
					album, artist, songs,
				});
				if (mine !== asked) return;
				if (!picked) {
					toast.error("Marble couldn’t open what you picked in Spotify.");
					return;
				}
				void player.playFrom({
					...picked, positionMs: command.positionMs, paused: command.paused,
					shuffle: command.shuffle ?? player.shuffle, repeat: command.repeat ?? player.repeat,
				});
				if (!command.queued.length) return;
				const queued = await songs(command.queued.slice(0, 50));
				if (mine === asked) for (const track of queued) queueNext(track);
			} catch (error) {
				if (mine === asked) toast.error(errorText(error));
			}
		}
	}

	/** After the current song and anything already queued by hand, like Spotify does. */
	function queueNext(track: Track) {
		const { items, cursor } = player.queue;
		let after = cursor + 1;
		while (items[after]?.sourceIndex === null) after++;
		player.enqueue(track, true);
		if (after > cursor + 1) player.moveQueued(cursor + 1, after);
	}
	$effect(() => {
		void [preferences.values.showOnSpotify, preferences.privateSession, player.signedIn];
		untrack(() => player.updateConnect());
	});
	onMount(() => {
		if (!desktop()) return;
		const listeners = [
			listen("spotify-connect-takeover", () => player.pauseForConnect()),
			listen("spotify-connect-lost", () => player.connectLost()),
			listen<ConnectCommand>("spotify-connect-command", ({ payload }) => void obey(payload)),
		];
		return () => { for (const listener of listeners) void listener.then((off) => off(), () => {}); };
	});
	onMount(bindZoom);
	onMount(() => attention.watch());
	onMount(bindSaver);
	$effect(() => void document.documentElement.toggleAttribute("data-resting", attention.resting));

	function key(event: KeyboardEvent) {
		if (event.key.toLowerCase() !== "f" || event.metaKey || event.ctrlKey || event.altKey || event.repeat || event.defaultPrevented) return;
		if (event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable], [role=menu], [role=listbox], [role=dialog]")) return;
		if (player.now && !ui.stage && !ui.finder && !ui.news && !ui.credits && !ui.equalizer && !ui.playlistDialog) ui.stage = "open";
	}
	onMount(() => updates.start());
	$effect(() => void applyZoom(preferences.values.zoom).catch((error) => toast.error(errorText(error))));
	onMount(() => watchWindow((error) => toast.error(errorText(error))));
	$effect(() => player.applyAudioSettings());
	$effect(() => { if (preferences.values.skipAi || preferences.values.tagAi) untrack(() => void blocks.refreshAi()); });

	$effect(() => {
		// Only signing in or out should start this, not the lists it fills.
		const signedIn = player.signedIn;
		untrack(() => {
			if (signedIn) void spotifyData.refresh();
			else spotifyData.clear();
		});
	});

	$effect(() => {
		const account = spotifyData.profile?.account;
		if (account && player.signedIn) untrack(() => player.connectAccount(account));
	});
	$effect(() => {
		void [preferences.values.rememberQueue, preferences.privateSession];
		untrack(() => player.updateHistorySettings());
	});

	$effect.pre(() => ui.setLyrics(page.url.pathname === "/lyrics"));

	// Derived, so it only fires when the song changes and not on every time update.
	const playing = $derived(player.now?.track.uri);
	const isPlaying = $derived(!!player.now?.playing);
	$effect(() => {
		const keys = bindMediaKeys((label) => toast(label, {
			id: "ssc-media-key", description: untrack(() => player.now?.track.title), duration: 1800,
		}));
		const stop = desktop() ? listen<string>("remote", ({ payload }) => keys.run(payload)) : undefined;
		$effect(() => {
			void playing;
			keys.show(untrack(() => player.now?.track), isPlaying);
		});
		return () => {
			keys.stop();
			void stop?.then((off) => off(), () => {});
		};
	});
	$effect(() => {
		if (playing && untrack(() => preferences.values.openNowPlaying)) ui.nowPlayingOpen = true;
	});

	onMount(() => screen.bind());
	onMount(() => void shortcuts.start().catch((error) => toast.error(errorText(error))));
	$effect(() => {
		if (!screen.open) return;
		void [player.now, player.positionMs, player.buffering];
		untrack(() => screen.send());
	});

	const showing = $derived(isPlaying && (screen.open || (!!ui.stage && attention.visible)));
	$effect(() => {
		if (!showing) return;
		void keepAwake(true).catch(() => { /* The display may just dim as usual. */ });
		return () => void keepAwake(false).catch(() => {});
	});

	// A playlist left on under a video is easy to forget, so it can step aside by itself.
	const aside = new StepAside();
	const stepsAside = $derived(mac && desktop() && preferences.values.otherSound !== "Keep playing");
	const sounding = $derived(isPlaying || player.buffering);
	let steppedAside = $state(false);
	$effect(() => {
		if (!stepsAside) return untrack(() => { aside.reset(); steppedAside = false; });
		if (!sounding && !steppedAside) {
			// Longer than the gap between two songs, so you paused it. Playing again starts afresh.
			const stopped = setTimeout(() => aside.reset(), 3000);
			return () => clearTimeout(stopped);
		}
		let current = true;
		const check = async () => {
			const apps = await othersPlaying().catch(() => null);
			if (!apps || !current) return;
			const next = aside.check(apps, sounding);
			if (next === "pause") {
				player.pause();
				toast("Paused for another app", { id: "marble-aside", duration: 2800 });
			} else if (next === "resume" && preferences.values.otherSound === "Pause, then carry on") {
				if (player.now && !sounding && !player.error) player.send({ action: "toggle" });
			}
			steppedAside = aside.waiting;
		};
		void check();
		const timer = setInterval(check, 1000);
		return () => { current = false; clearInterval(timer); };
	});

	// The DJ talks when its next kind of songs begins.
	$effect(() => {
		const [uri, on, waiting] = [playing, isPlaying, player.buffering];
		untrack(() => dj.hear(uri, on, waiting));
	});

	// Podcasts are long, so each episode remembers where you were.
	const episode = $derived(playing?.startsWith("spotify:episode:") && isPlaying ? playing : null);
	$effect(() => {
		if (!episode) return;
		const keep = () => {
			const now = player.now;
			if (now?.track.uri === episode && player.positionMs > 0) keepPlace(episode, player.positionMs, now.track.durationMs);
		};
		const timer = setInterval(keep, 5000);
		return () => { clearInterval(timer); untrack(keep); };
	});

	const song = $derived(player.now ? `${player.now.track.title} · ${player.now.track.artist}` : null);
	let icon = false;
	$effect(() => {
		const on = preferences.values.menuBar;
		if (!desktop() || (!on && !icon)) return;
		icon = on;
		void menuBar(on, song, isPlaying || player.buffering).catch((error) => toast.error(errorText(error)));
	});

	const tinted = $derived(preferences.values.coverAccent ? (player.now?.track.artwork ?? null) : null);
	$effect(() => {
		if (!tinted) return themes.tint(null);
		let current = true;
		void coverColour(tinted).then((colour) => { if (current) themes.tint(colour); });
		return () => (current = false);
	});

	// Have the lyrics ready before they're opened, for this song and the next.
	// The wait keeps skipping through songs from asking for every one.
	$effect(() => {
		if (!playing || !isPlaying) return;
		const wait = setTimeout(() => untrack(() => warmLyrics(player.now?.track, player.adjacent(1))), 1200);
		return () => clearTimeout(wait);
	});

	const update = $derived(updates.status);
	$effect(() => {
		if (update !== "ready" && update !== "available") return;
		const ready = update === "ready";
		// With automatic updates on, "available" only lasts until the download starts.
		if (!ready && untrack(() => preferences.values.autoUpdate)) return;
		untrack(() => toast(`Marble ${updates.version} is ${ready ? "ready" : "out"}`, {
			id: "marble-update",
			description: updates.notes || (ready ? "Restart to use it. Your song and place are kept." : undefined),
			duration: Infinity,
			action: ready
				? { label: "Restart", onClick: () => void updates.restart() }
				: { label: "Update", onClick: () => void updates.install() },
		}));
	});

	$effect(() => {
		const message = player.error;
		if (!message) return;
		let current = true;
		const clear = () => {
			if (current) player.error = null;
		};
		const id = untrack(() =>
			toast.error(message, { id: "ssc-player-error", duration: 8000, onDismiss: clear, onAutoClose: clear }),
		);
		return () => {
			current = false;
			toast.dismiss(id);
		};
	});

	const ownColours = ["/lyrics", "/playlist", "/artist", "/album", "/radio", "/genre", "/discover"];

	onNavigate((navigation) => {
		if (!document.startViewTransition || prefersReducedMotion.current) return;
		return new Promise((resolve) => {
			const transition = document.startViewTransition(async () => {
				resolve();
				await navigation.complete;
			});
			transition.ready.catch(() => {});
		});
	});

	// The page scrolls inside <main>, which SvelteKit doesn't reset itself.
	// Again next frame, in case the lyrics were still scrolling smoothly.
	afterNavigate(() => {
		main?.scrollTo(0, 0);
		requestAnimationFrame(() => main?.scrollTo(0, 0));
	});
</script>

<svelte:window onkeydown={key} />

<Tooltip.Provider delayDuration={400}>
	<div data-shell data-covered={ui.covered || undefined} inert={!!ui.stage} data-stars={effects.stars || undefined} class="bg-sidebar text-foreground fixed inset-0 isolate flex flex-col overflow-hidden">
		{#if effects.stars}<Stars />{/if}
		<TopBar />
		<div class="relative flex min-h-0 flex-1 px-(--gap) pb-(--gap)">
			<Sidebar />
			<main
				bind:this={main}
				data-part="page"
				class="bg-background @container relative isolate min-w-0 flex-1 overflow-y-auto rounded-(--panel-radius) p-6 [view-transition-name:page]"
			>
				{#if !ownColours.includes(page.url.pathname)}<Ambience shape="top" />{/if}
				{@render children()}
			</main>
			{#if ui.panel}
				<div
					class="ml-(--gap) flex min-h-0 shrink-0 rounded-(--panel-radius) max-[720px]:absolute max-[720px]:top-0 max-[720px]:right-(--gap) max-[720px]:bottom-(--gap) max-[720px]:z-10 max-[720px]:shadow-2xl"
					transition:slide={{ axis: "x", duration }}
				>
					<SidePanel />
				</div>
			{/if}
		</div>
		<PlayerBar />
	</div>
	{#if ui.stage}<Stage />{/if}
	<QuickFind />
	<RightClick />
	<WhatsNew />
	<CreditsDialog />
	<EqualizerDialog />
	<PlaylistDialog />
	<Toaster position="bottom-right" offset={{ bottom: 104, right: 16 }} closeButton />
</Tooltip.Provider>
