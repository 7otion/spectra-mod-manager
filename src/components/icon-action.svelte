<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';

	import { Button } from '@/components/ui/button';
	import * as Tooltip from '@/components/ui/tooltip';

	import { cn } from '@/lib/utils';

	type Props = {
		label: string;
		icon: LucideIcon;
		onclick: () => void;
		isDanger?: boolean;
	};

	let { label, icon: Icon, onclick, isDanger = false }: Props = $props();
</script>

<Tooltip.Root>
	<Tooltip.Trigger>
		{#snippet child({ props })}
			<Button
				{...props}
				variant="ghost"
				size="icon-sm"
				aria-label={label}
				class={cn(isDanger && 'text-status-missing')}
				{onclick}
			>
				<Icon />
			</Button>
		{/snippet}
	</Tooltip.Trigger>
	<Tooltip.Content>{label}</Tooltip.Content>
</Tooltip.Root>
