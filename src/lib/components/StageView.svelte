<script lang="ts">
	import Ambience from "$lib/components/Ambience.svelte";
	import Clock from "$lib/components/Clock.svelte";
	import CoverVideo from "$lib/components/CoverVideo.svelte";
	import Lyrics from "$lib/components/Lyrics.svelte";
	import { player } from "$lib/player.svelte";

	/** Puts the time across the top. Whatever contains this sets `--clock` and leaves room for it. */
	let { clock = false }: { clock?: boolean } = $props();

	/** A big cover beside huge lyrics, for full screen and the lyrics window. */
	const track = $derived(player.now?.track);
	let noLyrics = $state(false);
</script>

<Ambience />
<div class="bg-background/50 absolute inset-0 -z-10"></div>
{#if track}
	{#if clock}<Clock class="absolute inset-x-0 top-[4.5vh]" />{/if}
	<div class="shrink-0 text-center {clock ? (noLyrics ? 'w-[min(60vw,62vh-var(--clock))]' : 'w-[min(34vw,62vh-var(--clock))]') : noLyrics ? 'w-[min(60vw,64vh)]' : 'w-[min(34vw,60vh)]'}">
		<CoverVideo class="rounded-2xl shadow-2xl" videoClass="mx-auto aspect-[9/16] {clock ? 'h-[calc(66vh-var(--clock))]' : 'h-[66vh]'} max-w-full" />
		<p class="mt-[3vh] truncate text-[clamp(1.5rem,2.4vw,3rem)] leading-tight font-bold tracking-tight">{track.title}</p>
		<p class="text-muted-foreground mt-1 truncate text-[clamp(1rem,1.4vw,1.75rem)]">{track.artist}</p>
	</div>
	<div class={noLyrics ? "hidden" : "flex h-full min-w-0 flex-1 flex-col justify-center"}>
		<Lyrics stage fadeAbove={clock} bind:none={noLyrics} class="h-full {clock ? 'pt-[22vh]' : 'pt-[30vh]'} text-[clamp(2rem,3.6vw,4.75rem)] leading-[1.15]" />
	</div>
{/if}
