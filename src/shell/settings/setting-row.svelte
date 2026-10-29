<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';
	import type { LucideIcon } from '@lucide/svelte';

	import { cn } from '@/lib/utils';

	type Props = {
		title: string;
		icon?: LucideIcon;
		titleClass?: ClassValue;
		description: string;
		descriptionClass?: ClassValue;
		isStacked?: boolean;
		children: Snippet;
	};

	let {
		title,
		icon: Icon,
		titleClass,
		description,
		descriptionClass,
		isStacked = false,
		children,
	}: Props = $props();
</script>

<div
	class={cn(
		'grid min-h-13 items-center gap-3 border-t px-3 py-2 first:border-t-0',
		isStacked ? 'grid-cols-1 py-3' : 'grid-cols-[minmax(0,1fr)_auto]'
	)}
>
	<div class="flex min-w-0 flex-col gap-0.5">
		<span
			class={cn(
				'inline-flex items-center gap-1.5 text-md font-semibold',
				titleClass
			)}
		>
			{#if Icon}
				<Icon class="size-4 text-cyan-300" />
			{/if}
			{title}
		</span>
		<span class={cn('text-xs text-muted-foreground', descriptionClass)}>
			{description}
		</span>
	</div>
	{@render children()}
</div>
