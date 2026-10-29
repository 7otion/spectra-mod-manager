<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import FileTextIcon from '@lucide/svelte/icons/file-text';

	import RuledHeading from '@/components/ruled-heading.svelte';
	import { Button } from '@/components/ui/button';
	import * as Dialog from '@/components/ui/dialog';

	import { t } from '@/lib/i18n';
	import { AppStore } from '@/lib/store';

	import { LICENCES } from './licences';

	const GPL_URL = 'https://www.gnu.org/licenses/gpl-3.0.html';

	let { open = $bindable(false) }: { open: boolean } = $props();

	const appStore = AppStore.get();
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-[480px]">
		<Dialog.Header>
			<Dialog.Title>{t('settings.about.licences')}</Dialog.Title>
			<Dialog.Description class="text-pink-300">
				{t('settings.licences.description')}
			</Dialog.Description>
		</Dialog.Header>

		<div class="-mx-5 h-[min(420px,50vh)] overflow-y-auto">
			<div class="flex flex-col gap-5 px-5">
				{#each LICENCES as { group, items } (group)}
					<section class="flex flex-col">
						<RuledHeading class="mb-1">{t(group)}</RuledHeading>
						{#each items as item (item.name)}
							<div
								class="flex items-center justify-between gap-4 py-1.5"
							>
								<span class="truncate">{item.name}</span>
								<span
									class="shrink-0 font-mono text-xs text-muted-foreground"
								>
									{item.licence}
								</span>
							</div>
						{/each}
					</section>
				{/each}
			</div>
		</div>

		<Dialog.Footer>
			<Button
				variant="ghost"
				onclick={() => appStore.openThirdPartyLicences()}
			>
				<FileTextIcon />
				{t('settings.licences.fullTexts')}
			</Button>
			<Button variant="ghost" onclick={() => openUrl(GPL_URL)}>
				<ExternalLinkIcon />
				{t('settings.licences.readGpl')}
			</Button>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button {...props}>{t('common.close')}</Button>
				{/snippet}
			</Dialog.Close>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
