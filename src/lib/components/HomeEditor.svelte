<script lang="ts">
	import { Dialog } from "bits-ui";
	import ArrowDown from "@lucide/svelte/icons/arrow-down";
	import ArrowUp from "@lucide/svelte/icons/arrow-up";
	import Eye from "@lucide/svelte/icons/eye";
	import EyeOff from "@lucide/svelte/icons/eye-off";
	import IconButton from "$lib/components/IconButton.svelte";
	import { Button } from "$lib/components/ui/button";
	import { home } from "$lib/home.svelte";
	import { homeParts, type HomePart } from "$lib/homeLayout";

	const names = Object.fromEntries(homeParts.map(({ id, name }) => [id, name])) as Record<HomePart, string>;
	const hides = (id: HomePart) => home.layout.hidden.includes(id);
	const order = $derived(home.layout.order);
</script>

<Dialog.Root bind:open={home.editing}>
	<Dialog.Portal>
		<Dialog.Overlay class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 fixed inset-0 z-50 bg-black/50 duration-150" />
		<Dialog.Content class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-95 data-closed:zoom-out-95 bg-popover text-popover-foreground ring-foreground/10 fixed top-1/2 left-1/2 z-50 flex max-h-[85vh] w-[min(27rem,calc(100vw-2rem))] -translate-1/2 flex-col overflow-hidden rounded-2xl shadow-2xl ring-1 shadow-black/50 duration-150 outline-none">
			<div class="px-5 pt-5 pb-3">
				<Dialog.Title class="text-xl font-bold tracking-tight">Edit Home</Dialog.Title>
				<Dialog.Description class="text-muted-foreground text-sm">Hide what you don’t use, and move the rest.</Dialog.Description>
			</div>
			<ul class="min-h-0 flex-1 overflow-y-auto px-3">
				{#each order as id, i (id)}
					<li class="flex items-center gap-1 rounded-lg py-1 pl-2">
						<span class="min-w-0 flex-1 truncate text-sm font-medium {hides(id) ? 'text-muted-foreground' : ''}">{names[id]}</span>
						<IconButton label={`Move ${names[id]} up`} disabled={i === 0} onclick={() => home.move(i, i - 1)}><ArrowUp /></IconButton>
						<IconButton label={`Move ${names[id]} down`} disabled={i === order.length - 1} onclick={() => home.move(i, i + 1)}><ArrowDown /></IconButton>
						<IconButton label={`${hides(id) ? "Show" : "Hide"} ${names[id]}`} aria-pressed={!hides(id)} onclick={() => home.show(id, hides(id))}>{#if hides(id)}<EyeOff />{:else}<Eye />{/if}</IconButton>
					</li>
				{/each}
			</ul>
			<div class="flex justify-between gap-2 p-5 pt-4">
				<Button variant="ghost" class="px-4" onclick={() => home.reset()}>Reset</Button>
				<Button class="px-5" onclick={() => (home.editing = false)}>Done</Button>
			</div>
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
