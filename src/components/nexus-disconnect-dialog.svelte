<script lang="ts">
	import * as AlertDialog from '@/components/ui/alert-dialog';

	import { t } from '@/lib/i18n';
	import { NexusStore } from '@/lib/store';

	let { open = $bindable(false) }: { open: boolean } = $props();

	const nexusStore = NexusStore.get();

	async function disconnect(): Promise<void> {
		open = false;
		await nexusStore.disconnect();
	}
</script>

<AlertDialog.Root bind:open>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('settings.accounts.nexus.disconnectConfirm.title')}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('settings.accounts.nexus.disconnectConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={disconnect}>
				{t('settings.accounts.nexus.disconnectConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
