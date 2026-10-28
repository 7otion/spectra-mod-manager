<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import GlobeIcon from '@lucide/svelte/icons/globe';

	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import { LibraryStore } from '@/lib/store';

	let { mod }: { mod: Mod } = $props();

	const libraryStore = LibraryStore.get();
</script>

<div class="flex flex-wrap gap-1.5 pt-2">
	<Button
		variant="secondary"
		size="sm"
		disabled={!mod.folder || mod.isMissing}
		onclick={() => libraryStore.openFolder(mod)}
	>
		<FolderOpenIcon />
		{t('modDetails.actions.openFolder')}
	</Button>
	{#if mod.source === 'steam'}
		<Button
			variant="secondary"
			size="sm"
			onclick={() => libraryStore.openInSteam(mod)}
		>
			<ExternalLinkIcon />
			{t('modDetails.actions.openInSteam')}
		</Button>
	{/if}
	<Button
		variant="secondary"
		size="sm"
		disabled={!mod.webPageUrl}
		onclick={() => mod.webPageUrl && openUrl(mod.webPageUrl)}
	>
		<GlobeIcon />
		{t('modDetails.actions.browser')}
	</Button>
</div>
