<script lang="ts">
	import ArrowDownToLineIcon from '@lucide/svelte/icons/arrow-down-to-line';
	import ArrowUpToLineIcon from '@lucide/svelte/icons/arrow-up-to-line';
	import LocateIcon from '@lucide/svelte/icons/locate';

	import ResolveButton from '@/components/resolve-button.svelte';
	import { Button } from '@/components/ui/button';

	import type { Side } from '@/lib/conflict-sides';
	import { t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import Message from '@/lib/i18n/message.svelte';
	import type { Mod } from '@/lib/models';
	import {
		LibraryStore,
		LoadOrderStore,
		type ConflictKind,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	type Props = {
		kind: ConflictKind;
		mod: Mod;
		rival: Mod;
		side: Side;
		count: number;
		onlocate: (rival: Mod) => void;
		onresolve?: () => void;
		class?: string;
	};

	let {
		kind,
		mod,
		rival,
		side,
		count,
		onlocate,
		onresolve,
		class: className,
	}: Props = $props();

	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();

	const gameRule = $derived.by(() => {
		const modSlot = loadOrderStore.slotsByModId[mod.id];
		const rivalSlot = loadOrderStore.slotsByModId[rival.id];
		return modSlot && rivalSlot
			? libraryStore.gameRuleBetween(modSlot, rivalSlot)
			: null;
	});

	const relationKey = $derived.by((): MessageKey => {
		if (kind === 'files') return `loadOrder.conflicts.relation.${side}`;
		if (side === 'resolved') return 'loadOrder.records.relation.resolved';
		return side === 'beats'
			? 'loadOrder.records.relation.beats'
			: 'loadOrder.records.relation.loses';
	});
	const canReorder = $derived(
		kind === 'files' && (side === 'loses' || side === 'beats')
	);

	async function swapOrder(): Promise<void> {
		if (side === 'loses') await loadOrderStore.moveAfter(mod, rival);
		else await loadOrderStore.moveAfter(rival, mod);
	}
</script>

<div class={cn('flex items-center gap-3', className)}>
	<div class="min-w-0 flex-1">
		<p class="text-sm">
			<Message
				key={relationKey}
				values={{ title: rival.displayTitle, count }}
			>
				{#snippet value(text, name)}
					{#if name === 'title'}
						<i class="text-orange-100">{text}</i>
					{:else}
						{text}
					{/if}
				{/snippet}
			</Message>
		</p>
		{#if kind === 'files' && gameRule}
			<p class="text-xs text-status-warn">
				{t('loadOrder.conflicts.gameRule', {
					child: gameRule.child.displayTitle,
					parent: gameRule.parent.displayTitle,
				})}
			</p>
		{/if}
	</div>
	<div class="flex flex-wrap items-center gap-2">
		<Button variant="ghost" size="sm" onclick={() => onlocate(rival)}>
			<LocateIcon />
			{t('loadOrder.conflicts.locate')}
		</Button>
		{#if canReorder}
			<Button variant="secondary" size="sm" onclick={swapOrder}>
				{#if side === 'loses'}
					<ArrowDownToLineIcon />
					{t('loadOrder.conflicts.winOver')}
				{:else}
					<ArrowUpToLineIcon />
					{t('loadOrder.conflicts.letWin')}
				{/if}
			</Button>
		{/if}
		{#if onresolve}
			<ResolveButton
				isResolved={side === 'resolved'}
				onclick={onresolve}
			/>
		{/if}
	</div>
</div>
