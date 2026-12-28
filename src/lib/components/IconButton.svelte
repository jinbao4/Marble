<script lang="ts">
	import { mergeProps } from "bits-ui";
	import type { Snippet } from "svelte";
	import { Button, type ButtonProps } from "$lib/components/ui/button";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { cn } from "$lib/utils";

	/** `tip` shows more than the label when it's pointed at. */
	let { label, tip, class: className, children, ...rest }: ButtonProps & { label: string; tip?: Snippet } = $props();
</script>

<Tooltip.Root>
	<Tooltip.Trigger>
		{#snippet child({ props })}
			<Button
				variant="ghost"
				size="icon"
				aria-label={label}
				{...mergeProps(props, rest)}
				class={cn(
					"text-muted-foreground aria-pressed:text-primary transition duration-200 active:scale-95",
					className,
				)}
			>
				{@render children?.()}
			</Button>
		{/snippet}
	</Tooltip.Trigger>
	<Tooltip.Content sideOffset={6}>{#if tip}{@render tip()}{:else}{label}{/if}</Tooltip.Content>
</Tooltip.Root>
