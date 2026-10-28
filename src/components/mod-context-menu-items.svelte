<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';

	import * as ContextMenu from '@/components/ui/context-menu';

	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import { workshopPageUrl } from '@/lib/steam-links';
	import { LibraryStore } from '@/lib/store';
	import { copyToClipboard } from '@/lib/utils';

	type Props = {
		mod?: Mod;
		steamRef?: string;
	};

	let { mod, steamRef }: Props = $props();

	const libraryStore = LibraryStore.get();

	const steamId = $derived.by(() => {
		if (!mod) return steamRef ?? null;
		return mod.source === 'steam' ? mod.source_ref : null;
	});
	const pageUrl = $derived.by(() => {
		if (mod) return mod.webPageUrl;
		return steamRef ? workshopPageUrl(steamRef) : null;
	});
</script>

{#if mod}
	<ContextMenu.Item
		disabled={!mod.folder || mod.isMissing}
		onSelect={() => libraryStore.openFolder(mod!)}
	>
		{t('modDetails.actions.openFolder')}
	</ContextMenu.Item>
{/if}
{#if steamId}
	<ContextMenu.Item onSelect={() => libraryStore.openWorkshopItem(steamId)}>
		{t('modDetails.actions.openInSteam')}
	</ContextMenu.Item>
{/if}
{#if mod}
	<ContextMenu.Item
		disabled={!libraryStore.canOpenInRpfm(mod)}
		onSelect={() => libraryStore.openInRpfm(mod!)}
	>
		{t('modDetails.actions.rpfm')}
	</ContextMenu.Item>
{/if}
<ContextMenu.Item
	disabled={!pageUrl}
	onSelect={() => pageUrl && openUrl(pageUrl)}
>
	{t('modDetails.actions.browser')}
</ContextMenu.Item>
{#if steamId}
	<ContextMenu.Separator />
	<ContextMenu.Item
		onSelect={() =>
			copyToClipboard(steamId, t('modDetails.menu.steamIdCopied'))}
	>
		{t('modDetails.menu.copySteamId')}
	</ContextMenu.Item>
{/if}
