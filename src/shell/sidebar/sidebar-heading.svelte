<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		title: string;
		icon?: Snippet;
		children?: Snippet;
	};

	let { title, icon, children }: Props = $props();
</script>

<div
	class="flex items-center justify-between px-4 pb-2 font-macondo tracking-[0.2em] text-pink/90 uppercase"
>
	<span class="flex items-center gap-2">
		{@render icon?.()}
		{title}
	</span>
	<span class="flex items-center gap-1">{@render children?.()}</span>
</div>
