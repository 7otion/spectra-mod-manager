<script lang="ts">
	import ConflictCount from '@/components/conflict-count.svelte';
	import * as Dialog from '@/components/ui/dialog';

	import type { Side } from '@/lib/conflict-sides';
	import { t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import Message from '@/lib/i18n/message.svelte';
	import type { Mod } from '@/lib/models';
	import {
		LoadOrderStore,
		type ConflictKind,
		type ConflictTotals,
	} from '@/lib/store';

	type Props = {
		mod: Mod;
		kind: ConflictKind;
		totals: ConflictTotals;
		rivalCounts: Record<Side, number>;
	};

	let { mod, kind, totals, rivalCounts }: Props = $props();

	const loadOrderStore = LoadOrderStore.get();

	let explaining = $state<Side | null>(null);

	const slot = $derived(loadOrderStore.slotsByModId[mod.id] ?? null);

	function explainKey(side: Side, part: 'title' | 'body'): MessageKey {
		if (kind === 'files')
			return `loadOrder.conflicts.explain.${side}.${part}`;
		if (side === 'resolved')
			return `loadOrder.records.explain.resolved.${part}`;
		return side === 'beats'
			? `loadOrder.records.explain.beats.${part}`
			: `loadOrder.records.explain.loses.${part}`;
	}
</script>

{#snippet summary(side: Side, value: number, text: string)}
	<button
		type="button"
		class="flex cursor-pointer items-center gap-1.5 rounded-md px-1 py-0.5 text-foreground-2 decoration-foreground-4 underline-offset-3 hover:bg-fill-1 hover:underline"
		aria-haspopup="dialog"
		onclick={() => (explaining = side)}
	>
		<ConflictCount {side} count={value} />
		{text}
	</button>
{/snippet}

<div
	class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-foreground-2"
>
	{#if slot}
		<span>
			{t('loadOrder.conflicts.position', {
				number: slot.number,
				profile: loadOrderStore.profile?.name ?? '',
			})}
		</span>
	{/if}
	{@render summary(
		'loses',
		totals.loses,
		t('loadOrder.conflicts.summaryLoses', { count: rivalCounts.loses })
	)}
	{@render summary(
		'beats',
		totals.beats,
		t('loadOrder.conflicts.summaryBeats', { count: rivalCounts.beats })
	)}
	{#if totals.superseded}
		{@render summary(
			'superseded',
			totals.superseded,
			t('loadOrder.conflicts.summarySuperseded', {
				count: totals.superseded,
			})
		)}
	{/if}
	{#if totals.resolved}
		{@render summary(
			'resolved',
			totals.resolved,
			t('loadOrder.conflicts.summaryResolved')
		)}
	{/if}
	<span class="ml-auto text-sm text-status-warn">
		{t(`conflictsPage.rule.${kind}`)}
	</span>
</div>

<Dialog.Root
	open={explaining !== null}
	onOpenChange={(isOpen) => {
		if (!isOpen) explaining = null;
	}}
>
	<Dialog.Content class="max-w-xl">
		{#if explaining}
			<Dialog.Header>
				<Dialog.Title class="flex items-center gap-2">
					<ConflictCount
						side={explaining}
						count={totals[explaining]}
					/>
					{t(explainKey(explaining, 'title'))}
				</Dialog.Title>
			</Dialog.Header>
			<p class="text-base leading-relaxed text-foreground">
				<Message
					key={explainKey(explaining, 'body')}
					values={{
						mod: mod.displayTitle,
						files: totals[explaining],
						rows: totals[explaining],
						mods: rivalCounts[explaining],
					}}
				>
					{#snippet value(text, name)}
						{#if name === 'mod'}
							<b class="font-semibold italic">{text}</b>
						{:else}
							{text}
						{/if}
					{/snippet}
				</Message>
			</p>
		{/if}
	</Dialog.Content>
</Dialog.Root>
