<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import type { Artist } from "$lib/types";

	let { artist }: { artist: Artist } = $props();
</script>

<a
	href={`/artist?uri=${encodeURIComponent(artist.uri)}`}
	class="hover:bg-accent focus-visible:ring-ring/50 flex min-w-0 flex-col gap-3 rounded-xl p-3 transition-colors duration-200 outline-none focus-visible:ring-3"
>
	<Artwork src={artist.image} class="w-full rounded-full" />
	<span class="block truncate text-center text-sm font-medium">{artist.name}</span>
</a>
