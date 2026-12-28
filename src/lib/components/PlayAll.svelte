<script lang="ts">
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import type { Snippet } from "svelte";
	import { prepareTrack } from "$lib/actions";
	import type { TrackSet } from "$lib/trackSet.svelte";

	let { set, name, children }: { set: TrackSet; name: string; children?: Snippet } = $props();
</script>

<div class="my-5 flex items-start gap-4 [@media(max-height:44rem)]:my-4">
	<button
		class="bg-primary text-primary-foreground hover:bg-primary-active focus-visible:ring-ring/50 grid size-13 shrink-0 place-items-center rounded-xl transition duration-200 outline-none focus-visible:ring-3 active:scale-95"
		{@attach prepareTrack(set.current ? undefined : set.tracks[0])}
		aria-label="{set.playing ? 'Pause' : 'Play'} {name}"
		onclick={() => set.select()}
	>
		{#if set.playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
	</button>
	<!-- Buttons that don't fit go on a second line, still beside the play button. -->
	<div class="flex min-h-13 min-w-0 flex-wrap items-center gap-2">{@render children?.()}</div>
</div>
