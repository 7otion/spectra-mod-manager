<script lang="ts">
	import { Button } from '@/components/ui/button';
	import * as Card from '@/components/ui/card';

	import { t } from '@/lib/i18n';
	import { AppStore, AppUpdateStore } from '@/lib/store';

	import LicencesDialog from './licences-dialog.svelte';
	import SettingRow from './setting-row.svelte';
	import WhatsNewDialog from './whats-new-dialog.svelte';

	const appStore = AppStore.get();
	const appUpdateStore = AppUpdateStore.get();

	let isShowingLicences = $state(false);
	let isShowingWhatsNew = $state(false);

	const update = $derived(appUpdateStore.update);
	const updateDescription = $derived.by(() => {
		if (update)
			return t('settings.about.available', { version: update.version });
		if (appUpdateStore.isChecking) return t('settings.about.checking');
		if (appUpdateStore.isCheckedThisRun)
			return t('settings.about.upToDate');
		return t('settings.about.checkSchedule');
	});
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>{t('settings.sections.about')}</Card.Title>
	</Card.Header>
	<Card.Content class="gap-0 p-0">
		<SettingRow
			title={t('settings.about.version', { version: appStore.version })}
			description={updateDescription}
		>
			<div class="flex gap-1.5">
				{#if update}
					{#if appUpdateStore.changelog.length}
						<Button
							variant="secondary"
							size="sm"
							onclick={() => (isShowingWhatsNew = true)}
						>
							{t('settings.about.whatsNew')}
						</Button>
					{/if}
					<Button
						size="sm"
						disabled={appUpdateStore.isInstalling}
						onclick={() => appUpdateStore.install()}
					>
						{appUpdateStore.isInstalling
							? t('settings.about.updating')
							: t('settings.about.updateRestart')}
					</Button>
				{:else}
					<Button
						variant="secondary"
						size="sm"
						disabled={appUpdateStore.isChecking}
						onclick={() => appUpdateStore.check()}
					>
						{t('settings.about.checkNow')}
					</Button>
				{/if}
			</div>
		</SettingRow>
		<SettingRow
			title={t('settings.about.logs.title')}
			description={t('settings.about.logs.description')}
		>
			<Button
				variant="secondary"
				size="sm"
				onclick={() => appStore.openLogsFolder()}
			>
				{t('settings.about.logs.open')}
			</Button>
		</SettingRow>
		<SettingRow
			title={t('settings.about.notAffiliated.title')}
			description={t('settings.about.notAffiliated.description')}
		>
			<Button
				variant="ghost"
				size="sm"
				onclick={() => (isShowingLicences = true)}
			>
				{t('settings.about.licences')}
			</Button>
		</SettingRow>
	</Card.Content>
</Card.Root>

<LicencesDialog bind:open={isShowingLicences} />
{#if update}
	<WhatsNewDialog
		bind:open={isShowingWhatsNew}
		version={update.version}
		changelog={appUpdateStore.changelog}
	/>
{/if}
