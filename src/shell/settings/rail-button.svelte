<script lang="ts">
	import SettingsIcon from '@lucide/svelte/icons/settings';

	import RailAction from '@/shell/rail/rail-action.svelte';

	import { t } from '@/lib/i18n';
	import { AppStore } from '@/lib/store';

	import SettingsDialog from './settings-dialog.svelte';

	const appStore = AppStore.get();
</script>

<RailAction
	icon={SettingsIcon}
	label={t('settings.title')}
	isActive={appStore.isSettingsOpen}
	onclick={() => (appStore.isSettingsOpen = true)}
/>

<SettingsDialog bind:open={appStore.isSettingsOpen} />
