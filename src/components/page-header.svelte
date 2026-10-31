<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		title: string;
		children?: Snippet;
		toolbar?: Snippet;
	};

	let { title, children, toolbar }: Props = $props();
</script>

<header class="flex shrink-0 flex-col gap-5 px-9 pt-7 pb-5">
	<div class="flex h-11 items-center gap-6">
		<h1
			class="font-blackletter text-title leading-none font-medium [text-box:trim-both_cap_alphabetic]"
		>
			{title}
		</h1>
		{@render children?.()}
	</div>
	{#if toolbar}
		<div class="flex h-9 items-center gap-2">
			{@render toolbar()}
		</div>
	{/if}
</header>
