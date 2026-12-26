<script lang="ts">
	import { onMount } from "svelte";
	import { prefersReducedMotion } from "svelte/motion";
	import { fade } from "svelte/transition";
	import LoaderCircle from "@lucide/svelte/icons/loader-circle";
	import Minimize2 from "@lucide/svelte/icons/minimize-2";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import SkipBack from "@lucide/svelte/icons/skip-back";
	import SkipForward from "@lucide/svelte/icons/skip-forward";
	import { toast } from "svelte-sonner";
	import { errorText, keepAwake } from "$lib/api";
	import { attention } from "$lib/attention.svelte";
	import Ambience from "$lib/components/Ambience.svelte";
	import Cover from "$lib/components/Cover.svelte";
	import Lyrics from "$lib/components/Lyrics.svelte";
	import { Button } from "$lib/components/ui/button";
	import { fillScreen } from "$lib/desktop";
	import { player } from "$lib/player.svelte";
	import { ui } from "$lib/ui.svelte";

	const track = $derived(player.now?.track);
	const playing = $derived(!!player.now?.playing);
	const saver = ui.stage === "saver";
	const duration = $derived(prefersReducedMotion.current ? 0 : saver ? 900 : 250);

	let stage = $state<HTMLElement>();
	let noLyrics = $state(false);
	let controls = $state(false);
	let hide: ReturnType<typeof setTimeout>;

	function close() {
		ui.stage = null;
	}

	function wake() {
		controls = true;
		clearTimeout(hide);
		hide = setTimeout(() => (controls = false), 2500);
	}

	// Lines also pass under a resting mouse, so only real movement counts. A nudge
	// as it opens doesn't end the screen saver.
	const opened = performance.now();
	let from: { x: number; y: number } | undefined;
	function move(event: PointerEvent) {
		from ??= { x: event.screenX, y: event.screenY };
		if (Math.hypot(event.screenX - from.x, event.screenY - from.y) < 6) return;
		if (!saver) {
			from = undefined;
			wake();
		} else if (performance.now() - opened > 800) close();
		else from = undefined;
	}

	function key(event: KeyboardEvent) {
		// Media keys and shortcuts such as ⌘Q still do their own thing.
		if (event.metaKey || event.ctrlKey || event.altKey || event.key.startsWith("Media")) return;
		if (saver || event.key === "Escape" || event.key.toLowerCase() === "f") close();
		else if (event.key === " " && !(event.target instanceof HTMLButtonElement)) player.send({ action: "toggle" });
		else return void wake();
		event.preventDefault();
		event.stopPropagation();
	}

	onMount(() => {
		const before = document.activeElement;
		stage?.focus();
		const leave = fillScreen((error) => toast.error(errorText(error)));
		window.addEventListener("keydown", key, { capture: true });
		if (!saver) wake();
		return () => {
			clearTimeout(hide);
			window.removeEventListener("keydown", key, { capture: true });
			ui.covered = false;
			leave();
			if (before instanceof HTMLElement) before.focus();
		};
	});

	// The display stays on while there's music to show.
	$effect(() => {
		if (!playing || !attention.visible) return;
		void keepAwake(true).catch(() => { /* The display may just dim as usual. */ });
		return () => void keepAwake(false).catch(() => {});
	});
	$effect(() => {
		if (!track || (saver && !attention.focused)) close();
	});
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
	bind:this={stage}
	role="dialog"
	aria-modal="true"
	aria-label="Full screen"
	tabindex="-1"
	onpointermove={move}
	onpointerdown={() => (saver ? close() : wake())}
	transition:fade={{ duration }}
	onintroend={() => (ui.covered = true)}
	onoutrostart={() => (ui.covered = false)}
	class={[
		"bg-background text-foreground fixed inset-0 isolate z-40 flex items-center justify-center gap-[6vw] overflow-hidden px-[7vw] outline-none [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)]",
		!controls && "cursor-none [&_*]:cursor-none",
	]}
>
	<Ambience />
	<div class="bg-background/50 absolute inset-0 -z-10"></div>
	{#if track}
		<div class="shrink-0 text-center {noLyrics ? 'w-[min(60vw,64vh)]' : 'w-[min(34vw,60vh)]'}">
			<Cover src={track.artwork} class="rounded-2xl shadow-2xl" />
			<p class="mt-[3vh] truncate text-[clamp(1.5rem,2.4vw,3rem)] leading-tight font-bold tracking-tight">{track.title}</p>
			<p class="text-muted-foreground mt-1 truncate text-[clamp(1rem,1.4vw,1.75rem)]">{track.artist}</p>
		</div>
		<div class={noLyrics ? "hidden" : "flex h-full min-w-0 flex-1 flex-col justify-center"}>
			<Lyrics stage bind:none={noLyrics} class="h-full pt-[30vh] text-[clamp(2rem,3.6vw,4.75rem)] leading-[1.15] [--held:1.04]" />
		</div>
	{/if}

	{#if !saver}
		<div
			inert={!controls}
			class="absolute inset-x-0 bottom-[4vh] flex justify-center transition-opacity duration-300 {controls ? '' : 'opacity-0'}"
		>
			<div class="bg-popover/90 flex items-center gap-1 rounded-xl p-2 shadow-2xl">
				<Button variant="ghost" size="icon" aria-label="Previous" disabled={!player.canGoBack} onclick={() => player.step(-1)}><SkipBack class="fill-current" /></Button>
				<Button variant="ghost" size="icon" aria-label={playing ? "Pause" : "Play"} onclick={() => player.send({ action: "toggle" })}>
					{#if player.buffering}<LoaderCircle class="animate-spin" />
					{:else if playing}<Pause class="fill-current" />
					{:else}<Play class="fill-current" />{/if}
				</Button>
				<Button variant="ghost" size="icon" aria-label="Next" disabled={!player.canSkip} onclick={() => player.skip()}><SkipForward class="fill-current" /></Button>
				<Button variant="ghost" size="icon" aria-label="Leave full screen" onclick={close}><Minimize2 /></Button>
			</div>
		</div>
	{/if}
</div>
