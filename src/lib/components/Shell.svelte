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
	import CreditsDialog from "$lib/components/CreditsDialog.svelte";
	import WhatsNew from "$lib/components/WhatsNew.svelte";
	import { Toaster } from "$lib/components/ui/sonner";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { listen } from "@tauri-apps/api/event";
	import { coverColour } from "$lib/accent";
	import { desktop, errorText, keepAwake, menuBar } from "$lib/api";
	import { attention } from "$lib/attention.svelte";
	import { watchWindow } from "$lib/desktop";
	import { effects } from "$lib/effects.svelte";
	import { warmLyrics } from "$lib/lyricsCache";
	import { bindMediaKeys } from "$lib/mediaKeys";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import { bindSaver } from "$lib/saver";
	import { screen } from "$lib/screen.svelte";
	import { shortcuts } from "$lib/shortcuts.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { themes } from "$lib/themes.svelte";
	import { ui } from "$lib/ui.svelte";
	import { updates } from "$lib/updates.svelte";
	import { applyZoom, bindZoom } from "$lib/zoom";

	let { children } = $props();
	let main = $state<HTMLElement>();
	const duration = $derived(prefersReducedMotion.current ? 0 : 220);

	onMount(() => player.start());
	onMount(bindZoom);
	onMount(() => attention.watch());
	onMount(bindSaver);
	$effect(() => void document.documentElement.toggleAttribute("data-resting", attention.resting));

	// F goes full screen, unless you're typing or in a menu.
	function key(event: KeyboardEvent) {
		if (event.key.toLowerCase() !== "f" || event.metaKey || event.ctrlKey || event.altKey || event.repeat || event.defaultPrevented) return;
		if (event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable], [role=menu], [role=listbox], [role=dialog]")) return;
		if (player.now && !ui.stage && !ui.finder && !ui.news && !ui.credits) ui.stage = "open";
	}
	onMount(() => updates.start());
	$effect(() => void applyZoom(preferences.values.zoom).catch((error) => toast.error(errorText(error))));
	onMount(() => watchWindow((error) => toast.error(errorText(error))));
	$effect(() => player.applyAudioSettings());

	// Pull Spotify library/home data once signed in (falls back to local recents).
	$effect(() => {
		// Only signing in or out should start this, not the lists it fills.
		const signedIn = player.signedIn;
		untrack(() => {
			if (signedIn) void spotifyData.refresh();
			else spotifyData.clear();
		});
	});

	// Bring back the last queue, paused, once Spotify says whose it is.
	$effect(() => {
		const account = spotifyData.profile?.account;
		if (account && player.signedIn) untrack(() => player.connectAccount(account));
	});
	$effect(() => {
		void [preferences.values.rememberQueue, preferences.privateSession];
		untrack(() => player.updateHistorySettings());
	});

	// Opening the lyrics hides the right-hand panel until they close.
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

	// The display stays on while there's music to show.
	const showing = $derived(isPlaying && (screen.open || (!!ui.stage && attention.visible)));
	$effect(() => {
		if (!showing) return;
		void keepAwake(true).catch(() => { /* The display may just dim as usual. */ });
		return () => void keepAwake(false).catch(() => {});
	});

	// The menu bar's icon, with the song in its menu.
	const song = $derived(player.now ? `${player.now.track.title} · ${player.now.track.artist}` : null);
	let icon = false;
	$effect(() => {
		const on = preferences.values.menuBar;
		if (!desktop() || (!on && !icon)) return;
		icon = on;
		void menuBar(on, song, isPlaying || player.buffering).catch((error) => toast.error(errorText(error)));
	});

	// Buttons and highlights in the cover's colour, if that's on.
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

	// A new version says so once. Restarting is always up to you.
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

	// Errors pop up as a note. Closing it, or the next action, clears the error.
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

	// These pages already glow with the colours of what they show.
	const ownColours = ["/lyrics", "/playlist", "/artist", "/album", "/radio", "/genre", "/discover"];

	// Cross-fade between pages where the webview supports it.
	onNavigate((navigation) => {
		if (!document.startViewTransition || prefersReducedMotion.current) return;
		return new Promise((resolve) => {
			const transition = document.startViewTransition(async () => {
				resolve();
				await navigation.complete;
			});
			// A quick second navigation skips the first fade; that's expected.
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
				<!-- Floats over the page in a small window instead of squeezing it. -->
				<div
					class="ml-(--gap) flex min-h-0 shrink-0 rounded-(--panel-radius) max-[900px]:absolute max-[900px]:inset-y-0 max-[900px]:right-2 max-[900px]:z-10 max-[900px]:shadow-2xl"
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
	<Toaster position="bottom-right" offset={{ bottom: 104, right: 16 }} closeButton />
</Tooltip.Provider>
