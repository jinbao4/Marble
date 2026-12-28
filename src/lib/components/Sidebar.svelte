<script module lang="ts">
	import { MediaQuery } from "svelte/reactivity";
	import { preferences } from "$lib/preferences.svelte";
	import { ui } from "$lib/ui.svelte";

	const narrow = new MediaQuery("width < 1100px");
	/** In a narrow window the open side panel needs the library's room. Your own choice stays saved. */
	export const makesRoom = () => narrow.current && !!ui.panel;
	export const isSlim = () => preferences.values.slimLibrary || makesRoom();
</script>

<script lang="ts">
	import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
	import Plus from "@lucide/svelte/icons/plus";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import { downloads } from "$lib/downloads.svelte";
	import { MUSIC_URI, myMusic } from "$lib/music.svelte";
	import { folderLook } from "$lib/folderLook.svelte";
	import { page } from "$app/state";
	import type { Component } from "svelte";
	import Library from "@lucide/svelte/icons/library";
	import Music from "@lucide/svelte/icons/music";
	import Volume2 from "@lucide/svelte/icons/volume-2";
	import Trash2 from "@lucide/svelte/icons/trash-2";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import Folder from "@lucide/svelte/icons/folder";
	import FolderOpen from "@lucide/svelte/icons/folder-open";
	import { playTrack, prepareTrack } from "$lib/actions";
	import Artwork from "$lib/components/Artwork.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { libraryRows, savedOpenFolders, toggleFolder } from "$lib/folders";
	import { localFiles } from "$lib/localFiles.svelte";
	import { fadeEnd } from "$lib/look";
	import { player } from "$lib/player.svelte";
	import { recents } from "$lib/recents.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	const row =
		"hover:bg-accent aria-[current=page]:bg-muted focus-visible:ring-ring/50 flex w-full items-center gap-3 rounded-lg p-2 short:py-1.5 text-left transition-colors duration-200 outline-none focus-visible:ring-3";
	const openUri = $derived(page.url.pathname === "/playlist" ? page.url.searchParams.get("uri") : null);
	// Slim is a strip of covers; compact is a list of names. Slim wins.
	const slim = $derived(isSlim());
	const compact = $derived(preferences.values.compactLibrary && !slim);
	const cover = $derived(slim ? "size-11" : "size-11 short:size-9");
	const VIEW = "marble:library-view";
	const views = ["Playlists", "Albums", "Artists"] as const;
	let view = $state<(typeof views)[number]>(views.find((name) => name === localStorage.getItem(VIEW)) ?? "Playlists");
	const saved = $derived(view === "Albums"
		? spotifyData.albums.map(({ uri, name, image, artists }) => ({ uri, name, image, by: artists.map((artist) => artist.name).join(", "), page: "album" }))
		: view === "Artists" ? spotifyData.artists.map(({ uri, name, image }) => ({ uri, name, image, by: "Artist", page: "artist" })) : []);
	function look(name: (typeof views)[number]) {
		view = name;
		try { localStorage.setItem(VIEW, name); } catch { /* Playlists next time. */ }
	}
	const openThing = $derived(page.url.pathname === "/album" || page.url.pathname === "/artist" ? page.url.searchParams.get("uri") : null);
	let openFolders = $state.raw(savedOpenFolders());
	const rows = $derived(libraryRows(spotifyData.library, openFolders));
	const count = (n: number, name: string) => `${n.toLocaleString()} ${name}${n === 1 ? "" : "s"}`;
	const indent = (depth: number) => (depth && !slim ? `padding-left: ${0.5 + Math.min(depth, 4) * 0.75}rem` : undefined);
</script>

{#snippet item(image: string | null, title: string, subtitle: string, active: boolean, round = false)}
	{#if !compact}<Artwork small src={image} class="{cover} {round ? 'rounded-full' : ''}" />{/if}
	<span class={slim ? "sr-only" : "min-w-0 flex-1"}>
		<span class="block truncate text-sm font-medium {active ? 'text-primary' : ''}">{title}</span>
		{#if !compact}<span class="text-muted-foreground block truncate text-xs">{subtitle}</span>{/if}
	</span>
	{#if active && !slim && player.now?.playing}<Volume2 class="text-primary size-4 shrink-0" aria-label="Playing" />{/if}
{/snippet}

{#snippet own(href: string, name: string, detail: string, Icon: Component, active = false)}
	<a {href} title={name} aria-current={page.url.pathname === href ? "page" : undefined} class={row}>
		{#if !compact}<span class="bg-muted text-muted-foreground grid {cover} shrink-0 place-items-center rounded-md"><Icon class="size-5" /></span>{/if}
		<span class={slim ? "sr-only" : "min-w-0 flex-1"}>
			<span class="block truncate text-sm font-medium {active ? 'text-primary' : ''}">{name}</span>
			{#if !compact}<span class="text-muted-foreground block truncate text-xs">{detail}</span>{/if}
		</span>
		{#if active && !slim && player.now?.playing}<Volume2 class="text-primary size-4 shrink-0" aria-label="Playing" />{/if}
	</a>
{/snippet}

{#snippet folderIcon(open: boolean, size: string)}
	{#if open}<FolderOpen class={size} />{:else}<Folder class={size} />{/if}
{/snippet}

<nav aria-label="Your Library" data-part="library" class="bg-background mr-(--gap) flex shrink-0 flex-col overflow-hidden rounded-(--panel-radius) transition-[width] duration-200 {slim ? 'w-19' : 'w-60'}">
	<div class="flex h-14 short:h-12 shrink-0 items-center {slim ? 'justify-center' : 'justify-between pr-2 pl-4'}">
		<h2 class="flex items-center gap-2.5 text-sm font-semibold whitespace-nowrap">
			<Library class="text-muted-foreground size-5" /><span class={slim ? "sr-only" : ""}>Your Library</span>
		</h2>
		{#if !slim && !spotifyData.library.length && recents.items.length}
			<IconButton label="Clear library" onclick={() => recents.clear()}><Trash2 /></IconButton>
		{:else if !slim && player.signedIn}
			<IconButton label="New playlist" onclick={() => (ui.playlistDialog = { tracks: [] })}><Plus /></IconButton>
		{/if}
	</div>
	{#if !slim && (spotifyData.albums.length || spotifyData.artists.length)}
		<div class="flex shrink-0 gap-1 px-2 pb-2" role="group" aria-label="Show in library">
			{#each views as name (name)}
				<button class="text-muted-foreground hover:text-foreground aria-pressed:bg-accent aria-pressed:text-foreground focus-visible:ring-ring/50 h-8 flex-1 rounded-lg text-xs font-medium outline-none focus-visible:ring-3" aria-pressed={view === name} onclick={() => look(name)}>{name}</button>
			{/each}
		</div>
	{/if}

	<div class="relative min-h-0 flex-1 overflow-x-hidden overflow-y-auto px-2 pb-8 {fadeEnd}">
		{#if preferences.values.showLocalFiles}
			<label title="Add local files" class="{row} {slim ? 'justify-center' : ''} relative cursor-pointer text-sm font-medium focus-within:ring-2">
				<FolderOpen class="size-5 shrink-0" /><span class={slim ? "sr-only" : ""}>Add local files</span>
				<input type="file" accept="audio/*" multiple class="sr-only" onchange={(event) => {
					const input = event.currentTarget;
					if (input.files) localFiles.add(input.files);
					input.value = "";
				}} />
			</label>
			{#each localFiles.tracks as track, i (track.uri)}
				<div class="flex min-w-0 items-center">
				<button class="{row} min-w-0" title={track.title} onclick={() => {
					void player.playList("local", [...localFiles.tracks], i);
				}}>
					{@render item(null, track.title, track.artist, player.now?.track.uri === track.uri)}
				</button>
				{#if !slim}<QueueActions {track} />{/if}
				</div>
			{/each}
		{/if}
		{#if myMusic.folder !== null}{@render own("/music", "Your music", count(myMusic.songs.length, "song"), Music, player.playlistUri === MUSIC_URI)}{/if}
		{#if downloads.saved.length}{@render own("/downloads", "Downloads", count(downloads.saved.length, "episode"), ArrowDownToLine)}{/if}
		{#if spotifyData.libraryError && !slim}
			<div role="status" class="text-muted-foreground p-2 text-sm">
				<p>{spotifyData.libraryError}</p>
				<Button variant="secondary" size="sm" class="mt-2" onclick={() => spotifyData.refresh()}>
					Retry
				</Button>
			</div>
		{/if}
		{#if view !== "Playlists" && spotifyData.library.length}
			{#each saved as thing (thing.uri)}
				<a
					href={`/${thing.page}?uri=${encodeURIComponent(thing.uri)}`}
					aria-current={openThing === thing.uri ? "page" : undefined}
					title={thing.name}
					class={row}
				>
					{@render item(thing.image, thing.name, thing.by, player.playlistUri === thing.uri, thing.page === "artist")}
				</a>
			{:else}
				{#if !slim}<p class="text-muted-foreground p-2 text-sm">{view === "Albums" ? "Albums you save show up here." : "Artists you follow show up here."}</p>{/if}
			{/each}
		{:else if spotifyData.library.length}
			{#each rows as entry (entry.uri)}
				{#if entry.kind === "folder"}
					<button
						type="button"
						data-folder={entry.uri}
						aria-expanded={entry.open}
						title={entry.name}
						class={row}
						style={indent(entry.depth)}
						onclick={() => (openFolders = toggleFolder(openFolders, entry.uri))}
					>
						{#if compact}
							{@render folderIcon(entry.open, "text-muted-foreground size-4 shrink-0")}
						{:else if folderLook.pictures[entry.uri]}
							<Artwork small src={folderLook.pictures[entry.uri]} class={cover} />
						{:else}
							<span class="bg-muted text-muted-foreground grid {cover} shrink-0 place-items-center rounded-md">{@render folderIcon(entry.open, "size-5")}</span>
						{/if}
						<span class={slim ? "sr-only" : "min-w-0 flex-1"}>
							<span class="block truncate text-sm font-medium {!entry.open && entry.playlists.some((pl) => pl.uri === player.playlistUri) ? 'text-primary' : ''}">{entry.name}</span>
							{#if !compact}
								<span class="text-muted-foreground block truncate text-xs">{entry.playlists.length} {entry.playlists.length === 1 ? "playlist" : "playlists"}</span>
							{/if}
						</span>
						{#if !slim}<ChevronRight class="text-muted-foreground size-4 shrink-0 transition-transform duration-200 {entry.open ? 'rotate-90' : ''}" />{/if}
					</button>
				{:else}
					<a
						href={`/playlist?uri=${encodeURIComponent(entry.uri)}`}
						aria-current={openUri === entry.uri ? "page" : undefined}
						title={entry.playlist.name}
						class={row}
						style={indent(entry.depth)}
					>
						{@render item(entry.playlist.image, entry.playlist.name, "Playlist", player.playlistUri === entry.uri)}
					</a>
				{/if}
			{/each}
		{:else if spotifyData.loading}
			{#each { length: 7 }, i (i)}
				<div class="flex items-center gap-3 p-2 short:py-1.5">
					<Skeleton class="{cover} shrink-0" />
					<div class="flex-1 space-y-2 {slim ? 'hidden' : ''}"><Skeleton class="h-3 w-3/4" /><Skeleton class="h-2.5 w-1/2" /></div>
				</div>
			{/each}
		{:else if recents.items.length}
			{#each recents.items as track (track.uri)}
				<button class={row} title={track.title} {@attach prepareTrack(track)} onclick={() => playTrack(track)}>
					{@render item(track.artwork, track.title, track.artist, player.now?.track.uri === track.uri)}
				</button>
			{/each}
		{:else if !slim}
			<p class="text-muted-foreground p-2 text-sm">Songs you play show up here.</p>
		{/if}
	</div>
</nav>
