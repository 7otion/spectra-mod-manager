<script lang="ts" module>
	import { buttonVariants } from '@/components/ui/button';

	import { cn } from '@/lib/utils';

	export const HEADING_ACTION = cn(
		buttonVariants({ variant: 'ghost', size: 'xs' }),
		'h-auto gap-1 rounded-shell px-1 py-0.5 font-sans text-xs font-semibold tracking-normal text-pink-strong hover:bg-hover hover:text-pink-strong'
	);
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';

	import * as Tooltip from '@/components/ui/tooltip';

	type Props = {
		tooltip?: string;
		onclick?: () => void;
		children: Snippet;
	};

	let { tooltip, onclick, children }: Props = $props();
</script>

{#if tooltip}
	<Tooltip.Root>
		<Tooltip.Trigger {onclick} class={HEADING_ACTION}>
			{@render children()}
		</Tooltip.Trigger>
		<Tooltip.Content side="right">{tooltip}</Tooltip.Content>
	</Tooltip.Root>
{:else}
	<button type="button" {onclick} class={HEADING_ACTION}>
		{@render children()}
	</button>
{/if}
