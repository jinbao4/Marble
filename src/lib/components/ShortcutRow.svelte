<script lang="ts">
	import { onDestroy } from "svelte";
	import X from "@lucide/svelte/icons/x";
	import { toast } from "svelte-sonner";
	import { errorText } from "$lib/api";
	import SettingRow from "$lib/components/SettingRow.svelte";
	import { Button } from "$lib/components/ui/button";
	import { shortcutFrom, shortcuts, shortcutText, type ShortcutAction } from "$lib/shortcuts.svelte";

	let { action, name }: { action: ShortcutAction; name: string } = $props();
	const keys = $derived(shortcuts.keys[action]);
	const taken = $derived(shortcuts.taken.includes(action));
	let listening = $state(false);

	const report = (error: unknown) => toast.error(errorText(error));

	function listen(event: MouseEvent & { currentTarget: HTMLElement }) {
		// Safari's engine doesn't focus a button you click, and the keys go to whatever has focus.
		event.currentTarget.focus();
		listening = true;
		void shortcuts.pause().catch(report);
	}
	function finish(picked?: string | null) {
		if (!listening) return;
		listening = false;
		void (picked === undefined ? shortcuts.start() : shortcuts.set(action, picked)).catch(report);
	}
	onDestroy(() => finish());
	function key(event: KeyboardEvent) {
		if (!listening || event.key === "Tab") return;
		event.preventDefault();
		event.stopPropagation();
		if (event.key === "Escape") return finish();
		const picked = shortcutFrom(event);
		if (picked) finish(picked);
	}
</script>

<SettingRow setting={{ label: name, detail: taken ? "Another app already uses these keys." : undefined }}>
	<div class="flex items-center gap-1">
		{#if keys && !listening}
			<Button variant="ghost" size="icon" aria-label="Remove the shortcut for {name}" onclick={() => void shortcuts.set(action, null).catch(report)}><X /></Button>
		{/if}
		<Button
			variant="secondary"
			class="min-w-28 {listening ? 'ring-ring/60 ring-2' : ''} {taken ? 'text-destructive' : ''}"
			aria-label="{keys ? `Change ${shortcutText(keys)}` : 'Set a shortcut'} for {name}"
			onclick={listen}
			onkeydown={key}
			onblur={() => finish()}
		>
			{listening ? "Press keys…" : keys ? shortcutText(keys) : "Set"}
		</Button>
	</div>
</SettingRow>
