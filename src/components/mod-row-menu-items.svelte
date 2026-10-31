<script lang="ts">
	import ModContextMenuItems from '@/components/mod-context-menu-items.svelte';
	import TagChecklistItems from '@/components/tag-checklist-items.svelte';
	import * as ContextMenu from '@/components/ui/context-menu';

	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';

	type Props = {
		mods: readonly Mod[];
		onrename: (mod: Mod) => void;
		ondetails: (mod: Mod) => void;
	};

	let { mods, onrename, ondetails }: Props = $props();
</script>

<ContextMenu.Sub>
	<ContextMenu.SubTrigger>{t('loadOrder.menu.addTag')}</ContextMenu.SubTrigger
	>
	<ContextMenu.SubContent class="min-w-44">
		<TagChecklistItems {mods} menu="context" />
	</ContextMenu.SubContent>
</ContextMenu.Sub>
{#if mods.length === 1}
	<ContextMenu.Separator />
	<ContextMenu.Item onSelect={() => onrename(mods[0])}>
		{t('common.rename')}
	</ContextMenu.Item>
	<ContextMenu.Item onSelect={() => ondetails(mods[0])}>
		{t('loadOrder.menu.details')}
	</ContextMenu.Item>
	<ContextMenu.Separator />
	<ModContextMenuItems mod={mods[0]} />
{/if}
