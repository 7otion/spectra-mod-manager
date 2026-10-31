<script lang="ts">
	import type { Snippet } from 'svelte';

	import * as Card from '@/components/ui/card';

	import { cn } from '@/lib/utils';

	type Props = {
		class?: string;
		header?: Snippet;
		children: Snippet;
	};

	let { class: className, header, children }: Props = $props();
</script>

<Card.Root
	class={cn(
		'min-h-0 gap-0 rounded-xl border border-card-line bg-card-1 shadow-card',
		className
	)}
>
	{#if header}
		<Card.Header
			class="flex h-10 shrink-0 items-center gap-2 border-card-div px-3.5 py-0 text-sm text-label-soft"
		>
			{@render header()}
		</Card.Header>
	{/if}
	{@render children()}
</Card.Root>
