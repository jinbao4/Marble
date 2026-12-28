<script lang="ts">
	import { page } from "$app/state";
	import { genre } from "$lib/api";
	import DetailPage from "$lib/components/DetailPage.svelte";
	import PlaylistTile from "$lib/components/PlaylistTile.svelte";

	const uri = $derived(page.url.searchParams.get("uri") ?? "");
</script>

<DetailPage {uri} name="genre" load={genre}>
	{#snippet children(detail)}
		<header class="relative -mx-6 -mt-6 flex min-h-36 items-end overflow-hidden p-6 @3xl:min-h-52 [@media(max-height:44rem)]:min-h-32">
			<div class="absolute inset-0 opacity-70" style:background={detail.genre.colour}></div>
			<div class="from-background absolute inset-0 bg-gradient-to-t to-transparent"></div>
			<h1 class="relative text-3xl font-bold tracking-tight wrap-anywhere @lg:text-4xl @3xl:text-5xl">{detail.genre.name}</h1>
		</header>
		{#each detail.sections as { title, playlists }, i (i)}
			{#if playlists.length}
				<section class="mt-8 @3xl:mt-10">
					<h2 class="mb-1 text-xl font-semibold tracking-tight">{title}</h2>
					<div class="-mx-3 grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] @3xl:grid-cols-[repeat(auto-fill,minmax(10rem,1fr))]">
						{#each playlists as playlist (playlist.uri)}<PlaylistTile {playlist} subtitle={playlist.description} />{/each}
					</div>
				</section>
			{/if}
		{:else}
			<p class="text-muted-foreground mt-6">Nothing here yet.</p>
		{/each}
	{/snippet}
</DetailPage>
