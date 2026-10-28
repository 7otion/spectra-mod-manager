<script lang="ts">
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import LogOutIcon from '@lucide/svelte/icons/log-out';
	import XIcon from '@lucide/svelte/icons/x';

	import NexusConnectDialog from '@/components/nexus-connect-dialog.svelte';
	import NexusDisconnectDialog from '@/components/nexus-disconnect-dialog.svelte';
	import { Button } from '@/components/ui/button';
	import * as Card from '@/components/ui/card';
	import { Progress } from '@/components/ui/progress';

	import { formatDate, formatSize, t } from '@/lib/i18n';
	import {
		NexusStore,
		S7forgeStore,
		SchemasStore,
		SettingsStore,
	} from '@/lib/store';
	import { fromUnix } from '@/lib/values';

	import SettingRow from './setting-row.svelte';

	const nexusStore = NexusStore.get();
	const s7forgeStore = S7forgeStore.get();
	const schemasStore = SchemasStore.get();
	const settingsStore = SettingsStore.get();

	let isConnectingNexus = $state(false);
	let isDisconnectingNexus = $state(false);

	const steam = $derived(settingsStore.steamStatus);

	$effect(() => {
		settingsStore.refreshSteamStatus();
	});

	function update(): void {
		s7forgeStore.install();
	}
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>{t('settings.sections.accounts')}</Card.Title>
	</Card.Header>
	<Card.Content class="gap-0 p-0">
		<SettingRow
			title="Steam"
			titleClass="text-blue-400"
			description={t('settings.accounts.steam.description')}
		>
			{#if !steam}
				<span class="text-xs text-muted-foreground">
					{t('settings.accounts.steam.checking')}
				</span>
			{:else if steam.is_running}
				<span
					class="inline-flex items-center gap-1.5 text-xs font-semibold text-status-ok"
				>
					<CircleCheckIcon class="size-3.5" />
					{t('settings.accounts.steam.running')}
				</span>
			{:else}
				<span class="text-xs font-semibold text-muted-foreground">
					{steam.is_installed
						? t('settings.accounts.steam.notRunning')
						: t('settings.accounts.steam.notFound')}
				</span>
			{/if}
		</SettingRow>
		<SettingRow
			title="Nexus Mods"
			titleClass="text-orange-400"
			description={nexusStore.isConnected
				? t('settings.accounts.nexus.account', {
						name: nexusStore.userName ?? '',
					})
				: t('settings.accounts.nexus.notConnected')}
		>
			{#if nexusStore.isConnected}
				<Button
					variant="ghost"
					size="sm"
					onclick={() => (isDisconnectingNexus = true)}
				>
					<LogOutIcon />
					{t('settings.accounts.nexus.disconnect')}
				</Button>
			{:else}
				<Button
					variant="pink"
					size="sm"
					onclick={() => (isConnectingNexus = true)}
				>
					{t('settings.accounts.nexus.connect')}
				</Button>
			{/if}
		</SettingRow>
		<SettingRow
			title="s7forge"
			description={t('settings.accounts.s7forge.description')}
		>
			<div class="flex items-center gap-3">
				{#if s7forgeStore.isInstalling}
					<Progress
						value={s7forgeStore.downloadPercent}
						class="w-32"
					/>
					<span
						class="text-xs whitespace-nowrap text-muted-foreground"
					>
						{t('settings.accounts.s7forge.updating')}
					</span>
				{:else}
					{#if s7forgeStore.version}
						<span class="font-mono text-sm text-foreground-2">
							v{s7forgeStore.version}
						</span>
					{/if}
					{#if s7forgeStore.hasUpdate}
						<Button variant="secondary" size="sm" onclick={update}>
							<DownloadIcon />
							{t('settings.accounts.s7forge.updateTo', {
								version: s7forgeStore.latestVersion ?? '',
							})}
						</Button>
					{/if}
				{/if}
			</div>
		</SettingRow>
		<SettingRow
			title={t('settings.accounts.schemas.title')}
			description={t('settings.accounts.schemas.description')}
		>
			<div class="flex items-center gap-3">
				{#if !schemasStore.isSupported}
					<span class="text-xs text-muted-foreground">
						{t('settings.accounts.schemas.unavailable')}
					</span>
				{:else if schemasStore.isInstalling}
					<Progress
						value={schemasStore.downloadPercent}
						class="w-32"
					/>
					<span
						class="text-xs whitespace-nowrap text-muted-foreground"
					>
						{t('settings.accounts.schemas.updating')}
					</span>
				{:else if schemasStore.installed}
					<span
						class="text-xs whitespace-nowrap text-muted-foreground"
					>
						{t('settings.accounts.schemas.downloaded', {
							date: formatDate(
								fromUnix(schemasStore.installed.downloaded_at)
							),
							size: formatSize(schemasStore.installed.size_bytes),
						})}
					</span>
					{#if schemasStore.hasUpdate}
						<Button
							variant="secondary"
							size="sm"
							onclick={() => schemasStore.install()}
						>
							<DownloadIcon />
							{t('settings.accounts.schemas.update')}
						</Button>
					{:else}
						<Button
							variant="ghost"
							size="sm"
							disabled={schemasStore.isChecking}
							onclick={() => schemasStore.checkUpdate(true)}
						>
							{t('settings.accounts.schemas.check')}
						</Button>
					{/if}
					<Button
						variant="ghost"
						size="icon-sm"
						aria-label={t('settings.accounts.schemas.remove')}
						onclick={() => schemasStore.remove()}
					>
						<XIcon />
					</Button>
				{:else}
					<Button
						variant="secondary"
						size="sm"
						onclick={() => schemasStore.install()}
					>
						<DownloadIcon />
						{t('settings.accounts.schemas.download')}
					</Button>
				{/if}
			</div>
		</SettingRow>
	</Card.Content>
</Card.Root>

<NexusConnectDialog bind:open={isConnectingNexus} />
<NexusDisconnectDialog bind:open={isDisconnectingNexus} />
