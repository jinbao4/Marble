<script lang="ts">
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import type { Snippet } from "svelte";
	import { prepareTrack } from "$lib/actions";
	import type { TrackSet } from "$lib/trackSet.svelte";

	/** The big play button under a page's title. */
	let { set, name, children }: { set: TrackSet; name: string; children?: Snippet } = $props();
</script>

<div class="my-5 flex items-center gap-2">
	<button
		class="bg-primary text-primary-foreground hover:bg-primary-active focus-visible:ring-ring/50 mr-2 grid size-13 place-items-center rounded-xl transition duration-200 outline-none hover:scale-105 focus-visible:ring-3 active:scale-95"
		{@attach prepareTrack(set.current ? undefined : set.tracks[0])}
		aria-label="{set.playing ? 'Pause' : 'Play'} {name}"
		onclick={() => set.select()}
	>
		{#if set.playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
	</button>
	{@render children?.()}
</div>
