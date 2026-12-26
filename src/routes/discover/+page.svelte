<script lang="ts">
	import { onMount, untrack } from "svelte";
	import ChevronDown from "@lucide/svelte/icons/chevron-down";
	import ChevronUp from "@lucide/svelte/icons/chevron-up";
	import Link from "@lucide/svelte/icons/link";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import { playTrack } from "$lib/actions";
	import { errorText, previews } from "$lib/api";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import LikeButton from "$lib/components/LikeButton.svelte";
	import { Button } from "$lib/components/ui/button";
	import { player } from "$lib/player.svelte";
	import { copyLink } from "$lib/share";
	import type { Preview } from "$lib/types";

	let list = $state.raw<Preview[] | null>(null);
	let error = $state("");
	let attempt = $state(0);
	let at = $state(0);
	let feed = $state<HTMLElement>();
	let done = $state(0);
	let playing = $state(false);
	let clip: HTMLAudioElement;

	$effect(() => {
		attempt;
		if (!player.signedIn) {
			clip?.pause();
			list = null;
			return;
		}
		error = "";
		let current = true;
		previews().then((found) => { if (current) list = found.filter((item) => item.clip); }, (e) => { if (current) error = errorText(e); });
		return () => (current = false);
	});

	onMount(() => {
		clip = new Audio();
		const time = () => (done = clip.duration ? clip.currentTime / clip.duration : 0);
		const look = () => (playing = !clip.paused);
		clip.addEventListener("timeupdate", time);
		for (const name of ["play", "pause"]) clip.addEventListener(name, look);
		clip.addEventListener("ended", () => go(at + 1));
		return () => {
			clip.pause();
			clip.removeAttribute("src");
			clip.load();
		};
	});

	const src = $derived(list?.[at]?.clip);
	$effect(() => {
		const next = src;
		if (!clip || !next) return;
		// Only a new clip starts this again, not everything the player does.
		untrack(() => {
			done = 0;
			player.pause();
			clip.src = next;
			void clip.play().catch(() => (playing = false));
		});
	});
	const volume = $derived(player.now?.volume ?? player.volume);
	$effect(() => { if (clip) clip.volume = volume / 100; });
	// Starting music anywhere else stops the clip.
	const taken = $derived(!!player.now?.playing);
	$effect(() => { if (taken) clip?.pause(); });

	function go(to: number) {
		if (!list?.length) return;
		const next = Math.min(list.length - 1, Math.max(0, to));
		feed?.children[next]?.scrollIntoView({ behavior: "smooth" });
	}
	function scrolled() {
		if (feed) at = Math.round(feed.scrollTop / feed.clientHeight);
	}
	function toggle() {
		if (clip.paused) {
			player.pause();
			void clip.play().catch(() => {});
		} else clip.pause();
	}
	function key(event: KeyboardEvent) {
		if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || (event.target instanceof Element && event.target.closest("input, [role=menu], [role=dialog]"))) return;
		if (event.key === "ArrowDown") go(at + 1);
		else if (event.key === "ArrowUp") go(at - 1);
		else if (event.key === " " && !(event.target instanceof HTMLButtonElement)) toggle();
		else return;
		event.preventDefault();
	}
</script>

<svelte:window onkeydown={key} />

<h1 class="sr-only">Discover</h1>
{#if !player.signedIn}
	<p class="text-muted-foreground">Sign in to Spotify to discover music.</p>
{:else if error}
	<p role="alert">{error}</p>
	<Button variant="secondary" class="mt-4 px-4" onclick={() => attempt++}>Retry</Button>
{:else if !list}
	<p role="status" class="text-muted-foreground">Finding songs…</p>
{:else if !list.length}
	<p class="text-muted-foreground">Nothing new right now. Come back later.</p>
{:else}
	<div class="relative -m-6 h-[calc(100%+3rem)]">
		<div bind:this={feed} onscroll={scrolled} class="h-full snap-y snap-mandatory overflow-y-auto">
			{#each list as { track }, i (i)}
				<!-- Only the ones next to this one are built, so a long feed stays light. -->
				<section aria-label="{track.title} by {track.artist}" class="relative isolate flex h-full snap-start snap-always items-center justify-center overflow-hidden">
					{#if Math.abs(i - at) <= 1}
						{#if track.artwork}<img src={track.artwork} alt="" class="absolute inset-0 -z-10 size-full scale-125 object-cover opacity-50 blur-3xl" />{/if}
						<div class="from-background/80 absolute inset-0 -z-10 bg-gradient-to-t to-transparent"></div>
						<div class="w-[min(24rem,60%,55vh)]">
							<button onclick={toggle} aria-label={playing && i === at ? "Pause clip" : "Play clip"} class="group focus-visible:ring-ring/50 relative block w-full rounded-2xl shadow-2xl outline-none focus-visible:ring-3">
								<Artwork src={track.artwork} class="w-full rounded-2xl" />
								<span class="absolute inset-0 grid place-items-center rounded-2xl bg-black/40 text-white transition-opacity duration-200 {playing && i === at ? 'opacity-0 group-hover:opacity-100' : ''}">
									{#if playing && i === at}<Pause class="size-14 fill-current" />{:else}<Play class="size-14 fill-current" />{/if}
								</span>
							</button>
							<div class="bg-foreground/20 mt-5 h-1 overflow-hidden rounded-full"><div class="bg-foreground h-full origin-left" style:transform="scaleX({i === at ? done : 0})"></div></div>
							<div class="mt-4 flex items-center gap-2">
								<div class="min-w-0 flex-1">
									<p class="truncate text-2xl font-bold tracking-tight">{track.title}</p>
									<p class="text-foreground/75 truncate"><ArtistLinks {track} /></p>
								</div>
								<LikeButton {track} />
								<Button variant="ghost" size="icon" aria-label="Copy link" onclick={() => void copyLink(track.uri, track.title)}><Link /></Button>
							</div>
							<Button class="mt-4 w-full" size="lg" onclick={() => { clip.pause(); playTrack(track); }}>Play the full song</Button>
						</div>
					{/if}
				</section>
			{/each}
		</div>
		<div class="absolute top-1/2 right-6 flex -translate-y-1/2 flex-col gap-2">
			<Button variant="secondary" size="icon-lg" aria-label="Previous clip" disabled={at === 0} onclick={() => go(at - 1)}><ChevronUp /></Button>
			<Button variant="secondary" size="icon-lg" aria-label="Next clip" disabled={at >= list.length - 1} onclick={() => go(at + 1)}><ChevronDown /></Button>
		</div>
	</div>
{/if}
