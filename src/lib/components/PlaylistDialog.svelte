<script lang="ts">
	import { Dialog } from "bits-ui";
	import Check from "@lucide/svelte/icons/check";
	import Plus from "@lucide/svelte/icons/plus";
	import Search from "@lucide/svelte/icons/search";
	import Artwork from "$lib/components/Artwork.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { findNamed } from "$lib/finder";
	import { fadeEnd } from "$lib/look";
	import { playlistCache } from "$lib/playlistCache";
	import { playlistEdits } from "$lib/playlistEdits.svelte";
	import { choices, missingFrom } from "$lib/playlistRows";
	import { songIndex } from "$lib/songIndex.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import type { Playlist, Track } from "$lib/types";
	import { ui } from "$lib/ui.svelte";

	const USED = "marble:playlists-used";
	const asked = $derived(ui.playlistDialog);
	// Kept while it fades out.
	let shown = $state.raw(ui.playlistDialog);
	let query = $state("");
	let name = $state("");
	let naming = $state(false);
	let twice = $state.raw<Playlist | null>(null);
	let used = $state.raw<string[]>([]);

	$effect(() => {
		if (!asked) return;
		shown = asked;
		query = "";
		twice = null;
		naming = "rename" in asked || !asked.tracks.length;
		name = "rename" in asked ? asked.rename.name : "";
		try {
			const saved = JSON.parse(localStorage.getItem(USED) ?? "[]");
			used = Array.isArray(saved) ? saved : [];
		} catch { used = []; }
	});

	const tracks = $derived(shown && "tracks" in shown ? shown.tracks : []);
	const mine = $derived(choices(spotifyData.library, used));
	const found = $derived(query.trim() ? findNamed(mine, query, 50).map(({ item }) => item) : mine);
	const known = $derived(new Map(songIndex.lists.map((list) => [list.playlist.uri, list.tracks])));
	const inside = (list: Track[] | undefined) => !!list && tracks.length > 0 && !missingFrom(list, tracks).length;
	const has = (playlist: Playlist) => inside(known.get(playlist.uri));
	let picked = $state("");
	const title = $derived(!naming ? "Add to playlist" : shown && "rename" in shown ? "Rename playlist" : "New playlist");
	const close = () => (ui.playlistDialog = null);
	const setOpen = (open: boolean) => { if (!open) close(); };

	async function add(playlist: Playlist, sure = false) {
		if (picked) return;
		picked = playlist.uri;
		try {
			if (!sure) {
				const now = await playlistCache.load(playlist.uri).then((list) => list.tracks, () => known.get(playlist.uri));
				if (!asked) return;
				if (inside(now)) return void (twice = playlist);
			}
			if (!(await playlistEdits.add(playlist, tracks))) return;
		} finally { picked = ""; }
		try { localStorage.setItem(USED, JSON.stringify([playlist.uri, ...used.filter((uri) => uri !== playlist.uri)].slice(0, 8))); } catch { /* The order just stays. */ }
		close();
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const wanted = name.trim();
		if (!wanted || !shown) return;
		const done = "rename" in shown ? await playlistEdits.rename(shown.rename, wanted) : await playlistEdits.create(wanted, tracks);
		if (done) close();
	}
</script>

<Dialog.Root bind:open={() => !!asked, setOpen}>
	<Dialog.Portal>
		<Dialog.Overlay class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 fixed inset-0 z-50 bg-black/50 duration-150" />
		<Dialog.Content class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-95 data-closed:zoom-out-95 bg-popover text-popover-foreground ring-foreground/10 fixed top-1/2 left-1/2 z-50 flex max-h-[min(85vh,36rem)] w-[min(25rem,calc(100vw-2rem))] -translate-1/2 flex-col overflow-hidden rounded-2xl shadow-2xl ring-1 shadow-black/50 duration-150 outline-none">
			<div class="px-5 pt-5 pb-4">
				<Dialog.Title class="text-xl font-bold tracking-tight">{title}</Dialog.Title>
				<Dialog.Description class={tracks.length ? "text-muted-foreground truncate text-sm" : "sr-only"}>{tracks.length === 1 ? tracks[0].title : tracks.length ? `${tracks.length} songs` : title}</Dialog.Description>
			</div>
			{#if naming}
				<form class="space-y-5 px-5 pb-5" onsubmit={save}>
					<Input bind:value={name} aria-label="Playlist name" placeholder="Playlist name" maxlength={100} autofocus autocomplete="off" class="h-11 px-3.5" />
					<div class="flex justify-end gap-2">
						<Button variant="ghost" class="px-4" onclick={close}>Cancel</Button>
						<Button type="submit" class="px-4" disabled={!name.trim() || playlistEdits.busy}>{shown && "rename" in shown ? "Save" : "Create"}</Button>
					</div>
				</form>
			{:else if twice}
				<div class="space-y-5 px-5 pb-5">
					<p class="text-sm">{tracks.length === 1 ? "This song is" : "These songs are"} already in {twice.name}.</p>
					<div class="flex justify-end gap-2">
						<Button variant="ghost" class="px-4" onclick={() => (twice = null)}>Back</Button>
						<Button class="px-4" disabled={!!picked} onclick={() => twice && void add(twice, true)}>Add anyway</Button>
					</div>
				</div>
			{:else}
				{#if mine.length > 6}
					<div class="relative px-5 pb-3">
						<Search class="text-muted-foreground pointer-events-none absolute top-2.5 left-8 size-4" />
						<Input bind:value={query} aria-label="Find a playlist" placeholder="Find a playlist" autocomplete="off" class="h-9 pl-9" />
					</div>
				{/if}
				<div class="min-h-0 flex-1 overflow-y-auto px-3 pb-8 {fadeEnd}">
					{#if !query.trim()}
						<button class="hover:bg-foreground/10 focus-visible:ring-ring/50 flex w-full items-center gap-3 rounded-lg p-2 text-left text-sm font-medium outline-none focus-visible:ring-3" onclick={() => (naming = true)}>
							<span class="bg-foreground/10 grid size-10 shrink-0 place-items-center rounded-md"><Plus class="size-4.5" /></span>New playlist
						</button>
					{/if}
					{#each found as playlist (playlist.uri)}
						<button class="hover:bg-foreground/10 focus-visible:ring-ring/50 flex w-full items-center gap-3 rounded-lg p-2 text-left text-sm outline-none focus-visible:ring-3 disabled:opacity-50" disabled={!!picked} onclick={() => void add(playlist)}>
							<Artwork small src={playlist.image} class="size-10" />
							<span class="min-w-0 flex-1 truncate font-medium">{playlist.name}</span>
							{#if has(playlist)}<Check class="text-primary size-4" aria-label="Already in this playlist" />{/if}
						</button>
					{:else}
						{#if query.trim()}<p class="text-muted-foreground p-2 text-sm">None of your playlists match.</p>{/if}
					{/each}
				</div>
			{/if}
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
