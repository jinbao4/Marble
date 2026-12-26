<script lang="ts">
	import Ellipsis from "@lucide/svelte/icons/ellipsis";
	import SongItems from "$lib/components/SongItems.svelte";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { songMenu } from "$lib/rightClick";
	import type { Track } from "$lib/types";

	let { track, at, class: className = "" }: { track: Track; at?: number; class?: string } = $props();

	// A long list has a menu on every row, so each one is only built when it's first opened.
	let used = $state(false);
	let open = $state(false);
	const look = $derived(`text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:ring-ring/50 data-[state=open]:bg-foreground/10 grid size-8 shrink-0 place-items-center rounded-lg outline-none focus-visible:ring-3 ${className}`);

	/** The row around this button opens the same menu when it's right-clicked. */
	const row = (node: HTMLElement) => (node.parentElement ? songMenu(() => ({ track, at }))(node.parentElement) : undefined);
</script>

<span hidden {@attach row}></span>
{#if !used}
	<button
		type="button"
		aria-label={`More options for ${track.title}`}
		aria-haspopup="menu"
		aria-expanded="false"
		title="More options"
		class={look}
		onclick={() => (used = open = true)}
	>
		<Ellipsis class="size-4.5" />
	</button>
{:else}
<Menu.Root bind:open>
	<Menu.Trigger
		aria-label={`More options for ${track.title}`}
		title="More options"
		class={look}
	>
		<Ellipsis class="size-4.5" />
	</Menu.Trigger>
	<Menu.Content align="end" class="min-w-44">
		<SongItems {track} {at} />
	</Menu.Content>
</Menu.Root>
{/if}
