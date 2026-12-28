<script lang="ts">
	import Ambience from "$lib/components/Ambience.svelte";
	import Clock from "$lib/components/Clock.svelte";
	import CoverVideo from "$lib/components/CoverVideo.svelte";
	import Lyrics from "$lib/components/Lyrics.svelte";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";

	/** Puts the time across the top. Whatever contains this sets `--clock` and leaves room for it. */
	let { clock = false }: { clock?: boolean } = $props();

	const track = $derived(player.now?.track);
	let noLyrics = $state(false);
	let video = $state(false);
	// A video fills the left side and melts into the colours behind it. The lyrics stay where they are beside a still cover.
	const fill = $derived(video && preferences.values.fadeVideo);
	const roomy = $derived(noLyrics && !fill);
	// The clip cuts off the last sliver, where the browser draws a faint line even though the fade has ended.
	const melt = "absolute inset-y-0 left-0 -z-10 h-full w-[min(44vw,66vh)] rounded-none bg-transparent shadow-none animate-in fade-in duration-700 [mask-composite:intersect] [mask-repeat:no-repeat] [clip-path:inset(0_2px_0_0)] [mask-image:linear-gradient(to_right,#000_30%,#000e_44%,#000a_60%,#0005_75%,#0002_87%,#0000_97%),linear-gradient(to_top,#0000,#0003_12%,#000a_30%,#000_48%)]";
</script>

{#snippet names(big: boolean)}
	<p class="{big ? 'text-[clamp(2rem,4.5vw,6rem)]' : 'text-[clamp(1.5rem,2.4vw,3rem)]'} line-clamp-2 px-1 leading-tight font-bold text-balance tracking-tight">{track?.title}</p>
	<p class="text-muted-foreground mt-1 truncate {big ? 'text-[clamp(1.25rem,2vw,2.5rem)]' : 'text-[clamp(1rem,1.4vw,1.75rem)]'}">{track?.artist}</p>
{/snippet}

<Ambience />
<div class="bg-background/50 absolute inset-0 -z-10"></div>
{#if track}
	{#if clock}<Clock class="absolute inset-x-0 top-[4.5vh]" />{/if}
	<div class="shrink-0 {fill ? 'self-end pb-[7vh]' : 'text-center'} {clock ? (roomy ? 'w-[min(60vw,62vh-var(--clock),90vh-var(--clock)-9rem)]' : 'w-[min(34vw,62vh-var(--clock),90vh-var(--clock)-9rem)]') : roomy ? 'w-[min(60vw,64vh)]' : 'w-[min(34vw,60vh)]'}">
		<CoverVideo
			bind:showing={video}
			class="rounded-2xl shadow-2xl"
			videoClass={fill ? melt : `mx-auto aspect-[9/16] ${clock ? "h-[calc(66vh-var(--clock))]" : "h-[66vh]"} max-w-full`}
		/>
		{#if !fill}<div class="mt-[3vh]">{@render names(false)}</div>
		{:else if !noLyrics}<div class="animate-in fade-in duration-700">{@render names(false)}</div>{/if}
	</div>
	{#if fill && noLyrics}<div class="animate-in fade-in min-w-0 flex-1 duration-700">{@render names(true)}</div>{/if}
	<div class={noLyrics ? "hidden" : "flex h-full min-w-0 flex-1 flex-col justify-center"}>
		<Lyrics stage fadeAbove={clock} bind:none={noLyrics} class="h-full {clock ? 'pt-[22vh]' : 'pt-[30vh]'} text-[clamp(1.5rem,max(3.6vw,min(5vw,2rem)),4.75rem)] leading-[1.15]" />
	</div>
{/if}
