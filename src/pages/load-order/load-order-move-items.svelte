<script lang="ts">
	import * as ContextMenu from '@/components/ui/context-menu';
	import * as DropdownMenu from '@/components/ui/dropdown-menu';

	import { t } from '@/lib/i18n';
	import {
		LoadOrderStore,
		type LoadOrderRow,
		type SeparatorRow,
	} from '@/lib/store';
	import { tagColor } from '@/lib/tag-swatches';

	type Props = {
		rows: readonly LoadOrderRow[];
		menu: 'dropdown' | 'context';
		onpriority: () => void;
	};

	let { rows, menu, onpriority }: Props = $props();

	const loadOrderStore = LoadOrderStore.get();

	const Menu = $derived(menu === 'dropdown' ? DropdownMenu : ContextMenu);
	const targets = $derived<(SeparatorRow | null)[]>([
		null,
		...loadOrderStore.outline.filter(
			(row): row is SeparatorRow => row.kind === 'separator'
		),
	]);
</script>

{#snippet label(target: SeparatorRow | null)}
	{#if target}
		<span
			class="size-2 shrink-0 rounded-full"
			style:background-color={tagColor(target.separator.background_color)}
		></span>
		{target.separator.title}
	{:else}
		{t('loadOrder.move.top')}
	{/if}
{/snippet}

<Menu.Item onSelect={onpriority}>
	{t('loadOrder.move.priority')}
</Menu.Item>
<Menu.Separator />
<Menu.Label>{t('loadOrder.move.separator')}</Menu.Label>
{#each targets as target (target?.key ?? 0)}
	<Menu.Item onSelect={() => loadOrderStore.moveToSeparator(rows, target)}>
		{@render label(target)}
	</Menu.Item>
{/each}
