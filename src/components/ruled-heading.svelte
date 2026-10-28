<script lang="ts">
	import type { Snippet } from 'svelte';

	import { cn } from '@/lib/utils';

	type Props = {
		class?: string;
		children: Snippet;
	};

	let { class: className, children }: Props = $props();
</script>

<p
	class={cn(
		'flex items-center gap-2 text-sm font-semibold text-muted-foreground after:h-px after:flex-1 after:bg-border',
		className
	)}
>
	{@render children()}
</p>
