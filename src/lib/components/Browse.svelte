<script module lang="ts">
	import type { Genre } from "$lib/types";
	// The tiles hardly ever change, so once per run is enough.
	let kept: Genre[] | undefined;
</script>

<script lang="ts">
	import Play from "@lucide/svelte/icons/play";
	import { errorText, genres } from "$lib/api";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { ready } from "$lib/ready";

	/** What Search shows before you type: Discover and a tile for every genre. */
	let list = $state.raw(kept);
	let error = $state("");
	$effect(() => {
		if (!ready("genres") || list) return;
		let current = true;
		genres().then((found) => { kept = found; if (current) list = found; }, (e) => { if (current) error = errorText(e); });
		return () => (current = false);
	});
</script>

{#if ready("previews")}
	<a href="/discover" class="group focus-visible:ring-ring/50 from-primary/70 to-primary/20 mt-6 flex items-center gap-4 rounded-xl bg-gradient-to-br p-5 outline-none focus-visible:ring-3">
		<span class="bg-foreground text-background grid size-11 shrink-0 place-items-center rounded-lg transition-transform duration-200 group-hover:scale-105"><Play class="size-5 translate-x-px fill-current" /></span>
		<span><span class="block text-lg font-bold tracking-tight">Discover</span><span class="text-foreground/80 block text-sm">Swipe through 30-second clips.</span></span>
	</a>
{/if}
{#if ready("genres")}
	<h2 class="mt-8 mb-3 text-xl font-semibold tracking-tight">Browse all</h2>
	{#if error}
		<p role="alert" class="text-muted-foreground text-sm">{error}</p>
	{:else}
		<div class="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-4" role={list ? undefined : "status"} aria-label={list ? undefined : "Loading genres"}>
			{#each list ?? [] as { uri, name, colour, image } (uri)}
				<a href={`/genre?uri=${encodeURIComponent(uri)}`} style:background={colour}
					class="group focus-visible:ring-ring/50 relative block aspect-[8/5] overflow-hidden rounded-xl outline-none focus-visible:ring-3">
					<span class="absolute inset-0 bg-gradient-to-br from-black/5 to-black/35"></span>
					<span class="relative block p-3 text-lg leading-tight font-bold tracking-tight text-white wrap-anywhere">{name}</span>
					{#if image}<img src={image} alt="" loading="lazy" class="absolute -right-3 -bottom-2 size-[45%] rotate-[22deg] rounded-md object-cover shadow-lg transition-transform duration-300 group-hover:scale-110" />{/if}
				</a>
			{:else}
				{#each { length: 12 }, i (i)}<Skeleton class="aspect-[8/5] rounded-xl" />{/each}
			{/each}
		</div>
	{/if}
{:else}
	<p class="text-muted-foreground mt-6 text-sm">Type a song or artist in the search bar above.</p>
{/if}
