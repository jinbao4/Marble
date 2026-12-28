<script module lang="ts">
	const KEEP = 12;
	const FRESH_MS = 10 * 60 * 1000;
	const seen = new Map<string, { data: unknown; at: number }>();
</script>

<script lang="ts" generics="T">
	import type { Snippet } from "svelte";
	import { errorText } from "$lib/api";
	import { PICTURE, UNDER_BANNER } from "$lib/components/DetailHeader.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { player } from "$lib/player.svelte";

	let { uri, name, load, round = false, children }: {
		uri: string;
		name: string;
		load: (uri: string) => Promise<T>;
		round?: boolean;
		children: Snippet<[T]>;
	} = $props();

	let data = $state.raw<T | null>(null);
	let error = $state("");
	let attempt = $state(0);

	$effect(() => {
		attempt;
		const known = player.signedIn ? seen.get(uri) : undefined;
		data = (known?.data as T) ?? null;
		error = "";
		if (!player.signedIn || (known && Date.now() - known.at < FRESH_MS)) return;
		let active = true;
		load(uri).then(
			(result) => {
				seen.delete(uri);
				seen.set(uri, { data: result, at: Date.now() });
				if (seen.size > KEEP) seen.delete(seen.keys().next().value!);
				if (active) data = result;
			},
			(e) => { if (active && !known) error = errorText(e); },
		);
		return () => { active = false; };
	});
</script>

{#if !player.signedIn}
	<p class="text-muted-foreground">Sign in to Spotify to open this {name}.</p>
{:else if error}
	<p role="alert">{error}</p>
	<Button variant="secondary" class="mt-4 px-4" onclick={() => attempt++}>Retry</Button>
{:else if data}
	{@render children(data)}
{:else}
	<div role="status" aria-label="Loading {name}">
		<div class="flex items-end gap-4 @lg:gap-6 {round ? UNDER_BANNER : '@lg:pt-6 short:pt-0'}">
			<Skeleton class="{PICTURE} shrink-0 {round ? 'rounded-full' : 'rounded-xl'}" />
			<div class="flex-1 space-y-3"><Skeleton class="h-10 w-1/2" /><Skeleton class="h-4 w-1/3" /></div>
		</div>
		<div class="mt-10">
			{#each { length: 6 }, i (i)}
				<div class="flex items-center gap-3 p-2">
					<Skeleton class="size-10" />
					<div class="flex-1 space-y-2"><Skeleton class="h-3 w-1/3" /><Skeleton class="h-2.5 w-1/5" /></div>
				</div>
			{/each}
		</div>
	</div>
{/if}
