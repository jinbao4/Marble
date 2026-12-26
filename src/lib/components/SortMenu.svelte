<script lang="ts">
	import ArrowDown from "@lucide/svelte/icons/arrow-down";
	import ArrowDownUp from "@lucide/svelte/icons/arrow-down-up";
	import ArrowUp from "@lucide/svelte/icons/arrow-up";
	import { Button } from "$lib/components/ui/button";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { orders, type Sort } from "$lib/sort";

	/** Picking the order that's already on turns it around. */
	let { sort, onchange }: { sort: Sort; onchange: (sort: Sort) => void } = $props();
</script>

<Menu.Root>
	<Menu.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" class="text-muted-foreground ml-auto" aria-label="Sort: {sort.by}{sort.reversed ? ', reversed' : ''}">
				{sort.by}
				{#if sort.reversed}<ArrowUp />{:else}<ArrowDownUp />{/if}
			</Button>
		{/snippet}
	</Menu.Trigger>
	<Menu.Content align="end" class="min-w-48">
		{#each orders as by (by)}
			<Menu.Item
				closeOnSelect={by !== sort.by}
				class={by === sort.by ? "text-primary!" : ""}
				onSelect={() => onchange({ by, reversed: by === sort.by && !sort.reversed })}
			>
				{by}
				{#if by === sort.by}<span class="ml-auto">{#if sort.reversed}<ArrowUp class="text-primary!" />{:else}<ArrowDown class="text-primary!" />{/if}</span>{/if}
			</Menu.Item>
		{/each}
	</Menu.Content>
</Menu.Root>
