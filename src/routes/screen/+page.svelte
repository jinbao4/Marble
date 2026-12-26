<script lang="ts">
	import { onMount } from "svelte";
	import Maximize2 from "@lucide/svelte/icons/maximize-2";
	import Minimize2 from "@lucide/svelte/icons/minimize-2";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import X from "@lucide/svelte/icons/x";
	import { getCurrentWindow } from "@tauri-apps/api/window";
	import { attention } from "$lib/attention.svelte";
	import StageView from "$lib/components/StageView.svelte";
	import { Button } from "$lib/components/ui/button";
	import { player } from "$lib/player.svelte";
	import { followMain } from "$lib/screen.svelte";
	import { ui } from "$lib/ui.svelte";

	const here = getCurrentWindow();
	const playing = $derived(!!player.now?.playing);
	let full = $state(false);
	let controls = $state(false);
	let hide: ReturnType<typeof setTimeout>;

	// Counts as full screen, so it keeps moving while you use another window.
	ui.stage = "open";
	onMount(followMain);
	onMount(() => attention.watch());
	onMount(() => {
		const look = () => void here.isFullscreen().then((on) => (full = on), () => {});
		look();
		const stop = here.onResized(look);
		return () => {
			clearTimeout(hide);
			void stop.then((off) => off(), () => {});
		};
	});
	$effect(() => void document.documentElement.toggleAttribute("data-resting", attention.resting));

	// Themes and settings are changed in the main window. Opening again picks them up.
	function changed(event: StorageEvent) {
		if (event.key === "ssc:themes" || event.key === "ssc:preferences") location.reload();
	}
	function wake() {
		controls = true;
		clearTimeout(hide);
		hide = setTimeout(() => (controls = false), 2500);
	}
	const fill = (on: boolean) => void here.setFullscreen(on).catch(() => {});
	function key(event: KeyboardEvent) {
		if (event.metaKey || event.ctrlKey || event.altKey) return;
		if (event.key === " " && !(event.target instanceof HTMLButtonElement)) player.send({ action: "toggle" });
		else if (event.key.toLowerCase() === "f") fill(!full);
		else if (event.key === "Escape") void (full ? fill(false) : here.close());
		else return;
		event.preventDefault();
	}
</script>

<svelte:window oncontextmenu={(event) => event.preventDefault()} onkeydown={key} onstorage={changed} />

<div
	role="application"
	aria-label="Lyrics"
	data-tauri-drag-region
	onpointermove={wake}
	class={[
		"bg-background text-foreground fixed inset-0 isolate flex items-center justify-center gap-[6vw] overflow-hidden px-[7vw] [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)]",
		full && !controls && "cursor-none [&_*]:cursor-none",
	]}
>
	<StageView />
	{#if !player.now}<p class="text-muted-foreground">Play a song in Marble to see it here.</p>{/if}
	<div inert={!controls} class="absolute inset-x-0 bottom-[4vh] z-20 flex justify-center transition-opacity duration-300 {controls ? '' : 'opacity-0'}">
		<div class="bg-popover/90 flex items-center gap-1 rounded-xl p-2 shadow-2xl">
			<Button variant="ghost" size="icon" aria-label={playing ? "Pause" : "Play"} disabled={!player.now} onclick={() => player.send({ action: "toggle" })}>
				{#if playing}<Pause class="fill-current" />{:else}<Play class="fill-current" />{/if}
			</Button>
			<Button variant="ghost" size="icon" aria-label={full ? "Leave full screen" : "Full screen"} onclick={() => fill(!full)}>
				{#if full}<Minimize2 />{:else}<Maximize2 />{/if}
			</Button>
			<Button variant="ghost" size="icon" aria-label="Close" onclick={() => void here.close()}><X /></Button>
		</div>
	</div>
</div>
