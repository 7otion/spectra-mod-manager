<script lang="ts">
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import Undo2Icon from '@lucide/svelte/icons/undo-2';

	import IconAction from '@/components/icon-action.svelte';
	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import { cn } from '@/lib/utils';

	type Props = {
		isResolved: boolean;
		isCompact?: boolean;
		onclick: () => void;
		class?: string;
	};

	let {
		isResolved,
		isCompact = false,
		onclick,
		class: className,
	}: Props = $props();

	const label = $derived(
		t(isResolved ? 'conflictsPage.unresolve' : 'conflictsPage.resolve')
	);
	const Icon = $derived(isResolved ? Undo2Icon : CircleCheckIcon);
	const tone = $derived(
		isResolved
			? 'text-muted-foreground hover:text-foreground'
			: 'text-status-update/80 hover:text-status-update'
	);

	function handle(event: MouseEvent): void {
		event.stopPropagation();
		onclick();
	}
</script>

{#if isCompact}
	<IconAction
		{label}
		icon={Icon}
		size="icon-sm"
		class={cn('-my-0.5', tone, className)}
		onclick={handle}
	/>
{:else}
	<Button
		variant="ghost"
		size="sm"
		class={cn(tone, className)}
		onclick={handle}
	>
		<Icon />
		{label}
	</Button>
{/if}
