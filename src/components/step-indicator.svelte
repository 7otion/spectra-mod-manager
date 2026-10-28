<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';

	import { cn } from '@/lib/utils';

	type Props = {
		labels: readonly string[];
		current: number;
	};

	let { labels, current }: Props = $props();

	function markClass(index: number): string {
		if (index < current) return 'bg-status-ok/20 text-status-ok';
		if (index === current) return 'bg-pink text-pink-ink';
		return 'bg-fill-2';
	}
</script>

<p class="mb-3 flex gap-4 text-md">
	{#each labels as label, index (index)}
		<span
			class={cn(
				'flex items-center gap-1.5',
				index === current
					? 'font-semibold text-foreground'
					: 'text-muted-foreground'
			)}
		>
			<span
				class={cn(
					'grid size-5 place-items-center rounded-full text-xs',
					markClass(index)
				)}
			>
				{#if index < current}
					<CheckIcon class="size-3.5" />
				{:else}
					{index + 1}
				{/if}
			</span>
			{label}
		</span>
	{/each}
</p>
