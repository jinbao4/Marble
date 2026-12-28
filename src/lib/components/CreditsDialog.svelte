<script module lang="ts">
	import { remember } from "$lib/remember";
	import type { Credits } from "$lib/types";

	const recent = remember<Credits>(20);
</script>

<script lang="ts">
	import { Dialog } from "bits-ui";
	import { credits, errorText } from "$lib/api";
	import Artwork from "$lib/components/Artwork.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { ui } from "$lib/ui.svelte";

	const track = $derived(ui.credits);
	// Kept while it fades out.
	let shown = $state.raw(ui.credits);
	let found = $state.raw<Credits | null>(null);
	let error = $state("");

	$effect(() => {
		if (!track) return;
		shown = track;
		found = null;
		error = "";
		let current = true;
		recent(track.uri, () => credits(track.uri)).then((result) => { if (current) found = result; }, (e) => { if (current) error = errorText(e); });
		return () => (current = false);
	});
	const close = () => (ui.credits = null);
	const setOpen = (open: boolean) => { if (!open) close(); };
</script>

<Dialog.Root bind:open={() => !!track, setOpen}>
	<Dialog.Portal>
		<Dialog.Overlay class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 fixed inset-0 z-50 bg-black/50 duration-150" />
		<Dialog.Content class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-95 data-closed:zoom-out-95 bg-popover text-popover-foreground ring-foreground/10 fixed top-1/2 left-1/2 z-50 flex max-h-[90vh] w-[min(27rem,calc(100vw-2rem))] -translate-1/2 flex-col overflow-hidden rounded-2xl shadow-2xl ring-1 shadow-black/50 duration-150 outline-none">
			<div class="flex items-center gap-4 p-6 pb-5">
				<Artwork src={shown?.artwork} class="size-14 rounded-lg" />
				<div class="min-w-0">
					<Dialog.Title class="truncate text-xl font-bold tracking-tight">{shown?.title}</Dialog.Title>
					<Dialog.Description class="text-muted-foreground truncate text-sm">Credits</Dialog.Description>
				</div>
			</div>
			<div class="min-h-24 flex-1 space-y-5 overflow-y-auto px-6">
				{#if error}
					<p role="alert" class="text-sm">{error}</p>
				{:else if !found}
					<div role="status" aria-label="Loading credits" class="space-y-5">
						{#each { length: 3 }, i (i)}<div class="space-y-2"><Skeleton class="h-2.5 w-20" /><Skeleton class="h-3.5 w-40" /></div>{/each}
					</div>
				{:else if !found.groups.length && !found.ai}
					<p class="text-muted-foreground text-sm">Spotify has no credits for this song.</p>
				{:else}
					{#if found.ai}
						<section class="bg-foreground/[0.07] rounded-xl p-3.5">
							<h3 class="text-sm font-medium">{found.ai.label}</h3>
							{#if found.ai.summary}<p class="text-muted-foreground mt-0.5 text-sm">{found.ai.summary}</p>{/if}
						</section>
					{/if}
					{#each found.groups as { role, people } (role)}
						<section>
							<h3 class="text-muted-foreground text-xs font-medium">{role}</h3>
							<ul class="mt-1 space-y-0.5">
								{#each people as { name, uri }, i (i)}
									<li class="font-medium">
										{#if uri?.startsWith("spotify:artist:")}
											<a href={`/artist?uri=${encodeURIComponent(uri)}`} onclick={close} class="outline-none hover:underline focus-visible:underline">{name}</a>
										{:else}{name}{/if}
									</li>
								{/each}
							</ul>
						</section>
					{/each}
					{#if found.sources.length}<p class="text-muted-foreground text-xs">Source: {found.sources.join(", ")}</p>{/if}
				{/if}
			</div>
			<div class="px-6 pt-4 pb-6"><Button class="bg-foreground/10! hover:bg-foreground/15! w-full" size="lg" variant="ghost" onclick={close}>Close</Button></div>
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
