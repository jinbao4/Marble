<script lang="ts" generics="T extends { uri: string }">
	import type { Snippet } from "svelte";

	/** As many covers as fit side by side, on one line. */
	let { items, lines = 1, tile }: { items: readonly T[]; lines?: number; tile: Snippet<[T]> } = $props();
	// Each is at least 8.5rem wide, 0.25rem apart.
	let width = $state(0);
	const fits = $derived(Math.max(1, Math.floor((width + 4) / 140)) * lines);
</script>

<div bind:clientWidth={width} class="-mx-3 grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-1">
	{#each items.slice(0, fits) as item (item.uri)}{@render tile(item)}{/each}
</div>
