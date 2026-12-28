<script lang="ts">
	import ArrowDown from "@lucide/svelte/icons/arrow-down";
	import ArrowUp from "@lucide/svelte/icons/arrow-up";
	import Ban from "@lucide/svelte/icons/ban";
	import Disc3 from "@lucide/svelte/icons/disc-3";
	import Heart from "@lucide/svelte/icons/heart";
	import Link from "@lucide/svelte/icons/link";
	import ArrowUpToLine from "@lucide/svelte/icons/arrow-up-to-line";
	import ListMusic from "@lucide/svelte/icons/list-music";
	import ListEnd from "@lucide/svelte/icons/list-end";
	import ListPlus from "@lucide/svelte/icons/list-plus";
	import ListStart from "@lucide/svelte/icons/list-start";
	import MicVocal from "@lucide/svelte/icons/mic-vocal";
	import Radio from "@lucide/svelte/icons/radio";
	import ScrollText from "@lucide/svelte/icons/scroll-text";
	import Trash2 from "@lucide/svelte/icons/trash-2";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { toast } from "svelte-sonner";
	import { blocks } from "$lib/blocks.svelte";
	import { neverPlay } from "$lib/neverPlay";
	import { saveSong } from "$lib/saveSong";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { likedSongs } from "$lib/likedSongs.svelte";
	import { player } from "$lib/player.svelte";
	import { playlistCache } from "$lib/playlistCache";
	import { playlistEdits } from "$lib/playlistEdits.svelte";
	import { ready } from "$lib/ready";
	import { copyLink } from "$lib/share";
	import { spotifyLink } from "$lib/spotifyLink";
	import type { Track } from "$lib/types";
	import { ui } from "$lib/ui.svelte";

	/** What a song's menu offers. `at` is its place in the queue, and `full` adds what its row already has buttons for. */
	let { track, at, full = false }: { track: Track; at?: number; full?: boolean } = $props();

	const song = $derived(track.uri.startsWith("spotify:track:"));
	const liked = $derived(likedSongs.has(track.uri));
	const artists = $derived(track.artists ?? []);
	const skipped = $derived(blocks.has(track));
	const last = $derived(player.queue.items.length - 1);
	const next = $derived(player.queue.cursor + 1);
	const open = (page: string, uri: string) => void goto(`/${page}?uri=${encodeURIComponent(uri)}`);

	// Set when this is a row of the playlist on screen and the playlist is yours to change.
	const list = $derived(page.url.pathname === "/playlist" && at === undefined && track.uid ? page.url.searchParams.get("uri") ?? "" : "");
	const row = $derived.by(() => {
		void playlistEdits.version;
		const known = list ? playlistCache.get(list) : undefined;
		return known?.playlist.editable ? known.tracks.findIndex((one) => one.uid === track.uid) : -1;
	});

	function add(first: boolean) {
		player.enqueue(track, first);
		toast.success(first ? "Playing next" : "Added to queue", {
			id: "ssc-enqueued", description: track.title, duration: 2800,
			action: { label: "View queue", onClick: () => { ui.queueOpen = true; } },
		});
	}
</script>

{#if at === undefined}
	{#if player.queue.current}<Menu.Item disabled={skipped} onSelect={() => add(true)}><ListStart />Play next</Menu.Item>{/if}
	<Menu.Item disabled={skipped} onSelect={() => add(false)}><ListPlus />Add to queue</Menu.Item>
{:else}
	<Menu.Item disabled={at <= next} onSelect={() => player.moveQueued(at, next)}><ListStart />Play next</Menu.Item>
	<Menu.Item disabled={at <= next} onSelect={() => player.moveQueued(at, at - 1)}><ArrowUp />Move up</Menu.Item>
	<Menu.Item disabled={at >= last} onSelect={() => player.moveQueued(at, at + 1)}><ArrowDown />Move down</Menu.Item>
	<Menu.Item disabled={at >= last} onSelect={() => player.moveQueued(at, last)}><ListEnd />Move to end</Menu.Item>
	<Menu.Item onSelect={() => player.removeQueued(at)}><Trash2 />Remove from queue</Menu.Item>
{/if}
{#if full && song && player.signedIn}
	<Menu.Item disabled={likedSongs.pending(track.uri)} onSelect={() => void saveSong(track, !liked)}>
		<Heart class={liked ? "text-primary! fill-current" : ""} />{liked ? "Remove from Liked Songs" : "Save to Liked Songs"}
	</Menu.Item>
{/if}
{#if song && player.signedIn}
	<Menu.Item onSelect={() => (ui.playlistDialog = { tracks: [track] })}><ListMusic />Add to playlist…</Menu.Item>
{/if}
{#if row >= 0}
	{#if row > 0}<Menu.Item disabled={playlistEdits.busy} onSelect={() => void playlistEdits.move(list, track, 0)}><ArrowUpToLine />Move to top</Menu.Item>{/if}
	<Menu.Item disabled={playlistEdits.busy} onSelect={() => void playlistEdits.remove(list, track)}><Trash2 />Remove from this playlist</Menu.Item>
{/if}
{#if artists.length || track.albumUri || (song && (ready("radio") || ready("credits")))}
	<Menu.Separator />
	{#if artists.length === 1}
		<Menu.Item onSelect={() => open("artist", artists[0].uri)}><MicVocal />Go to artist</Menu.Item>
	{:else if artists.length}
		<Menu.Sub>
			<Menu.SubTrigger><MicVocal />Go to artist</Menu.SubTrigger>
			<Menu.SubContent class="min-w-40">
				{#each artists as artist (artist.uri)}<Menu.Item onSelect={() => open("artist", artist.uri)}>{artist.name}</Menu.Item>{/each}
			</Menu.SubContent>
		</Menu.Sub>
	{/if}
	{#if track.albumUri}<Menu.Item onSelect={() => track.albumUri && open("album", track.albumUri)}><Disc3 />Go to album</Menu.Item>{/if}
	{#if song && ready("radio")}<Menu.Item onSelect={() => open("radio", track.uri)}><Radio />Song radio</Menu.Item>{/if}
	{#if song && ready("credits")}<Menu.Item onSelect={() => (ui.credits = track)}><ScrollText />View credits</Menu.Item>{/if}
{/if}
{#if song}
	<Menu.Separator />
	<Menu.Sub>
		<Menu.SubTrigger><Ban />Never play</Menu.SubTrigger>
		<Menu.SubContent class="max-w-64 min-w-44">
			<Menu.CheckboxItem closeOnSelect checked={blocks.blocked(track.uri)} onCheckedChange={(on) => neverPlay({ uri: track.uri, name: track.title }, on)}>This song</Menu.CheckboxItem>
			{#each artists as artist (artist.uri)}
				<Menu.CheckboxItem closeOnSelect checked={blocks.blocked(artist.uri)} onCheckedChange={(on) => neverPlay(artist, on)}>
					<span class="min-w-0"><span class="block truncate">{artist.name}</span>{#if blocks.listed(artist.uri)}<span class="text-muted-foreground block text-xs">On the AI list</span>{/if}</span>
				</Menu.CheckboxItem>
			{/each}
		</Menu.SubContent>
	</Menu.Sub>
{/if}
{#if full && spotifyLink(track.uri)}
	<Menu.Separator />
	<Menu.Item onSelect={() => void copyLink(track.uri, track.title)}><Link />Copy link</Menu.Item>
{/if}
