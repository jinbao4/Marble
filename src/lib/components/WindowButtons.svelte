<script lang="ts">
	import Copy from "@lucide/svelte/icons/copy";
	import Minus from "@lucide/svelte/icons/minus";
	import Square from "@lucide/svelte/icons/square";
	import X from "@lucide/svelte/icons/x";
	import { getCurrentWindow } from "@tauri-apps/api/window";
	import { errorText } from "$lib/api";
	import IconButton from "$lib/components/IconButton.svelte";
	import { player } from "$lib/player.svelte";

	const current = getCurrentWindow();
	let maximized = $state(false);

	// Snapping, shortcuts and double clicks change it too, so ask after every resize.
	$effect(() => {
		const check = () => void current.isMaximized().then((value) => (maximized = value), () => {});
		check();
		const stop = current.onResized(check);
		return () => void stop.then((unlisten) => unlisten(), () => {});
	});

	const run = (action: Promise<void>) => void action.catch((error) => (player.error = errorText(error)));
</script>

<div class="flex items-center">
	<IconButton label="Minimize" onclick={() => run(current.minimize())}><Minus /></IconButton>
	<IconButton label={maximized ? "Restore" : "Maximize"} onclick={() => run(current.toggleMaximize())}>
		{#if maximized}<Copy class="size-3.5 -scale-x-100" />{:else}<Square class="size-3.5" />{/if}
	</IconButton>
	<IconButton label="Close" class="hover:bg-red-600 hover:text-white" onclick={() => run(current.close())}><X /></IconButton>
</div>
