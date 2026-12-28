<script lang="ts">
	import { blocks } from "$lib/blocks.svelte";
	import type { Track } from "$lib/types";

	/** The small marks before a song's artists. */
	let { track }: { track: Pick<Track, "explicit" | "artists"> } = $props();
	const box = "bg-muted-foreground text-background mr-1.5 inline-flex h-3.5 min-w-3.5 items-center justify-center rounded-[2px] align-middle text-[10px] leading-none font-bold";
</script>

{#if track.explicit}<span class={box} title="Explicit"><span aria-hidden="true">E</span><span class="sr-only">Explicit</span></span>{/if}{#if blocks.tagged(track)}<span class="{box} px-0.5" title="On a public list of AI artists"><span aria-hidden="true">AI</span><span class="sr-only">On a public list of AI artists</span></span>{/if}
