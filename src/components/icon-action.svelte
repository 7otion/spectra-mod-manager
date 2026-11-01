<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';

	import { Button, type ButtonSize } from '@/components/ui/button';
	import * as Tooltip from '@/components/ui/tooltip';

	import { cn } from '@/lib/utils';

	type Props = {
		label: string;
		icon: LucideIcon;
		onclick: (event: MouseEvent) => void;
		isDanger?: boolean;
		size?: ButtonSize;
		class?: string;
	};

	let {
		label,
		icon: Icon,
		onclick,
		isDanger = false,
		size = 'icon-sm',
		class: className,
	}: Props = $props();
</script>

<Tooltip.Root>
	<Tooltip.Trigger {onclick}>
		{#snippet child({ props })}
			<Button
				{...props}
				variant="ghost"
				{size}
				aria-label={label}
				class={cn(isDanger && 'text-status-missing', className)}
			>
				<Icon />
			</Button>
		{/snippet}
	</Tooltip.Trigger>
	<Tooltip.Content>{label}</Tooltip.Content>
</Tooltip.Root>
