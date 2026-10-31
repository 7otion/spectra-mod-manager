<script lang="ts">
	import { goto } from '$app/navigation';

	import {
		NO_VERDICT_COLOR,
		VERDICT_MARKS,
	} from '@/components/save-verdict.svelte';

	import { t } from '@/lib/i18n';
	import { SavesStore } from '@/lib/store';

	const savesStore = SavesStore.get();

	const latest = $derived(savesStore.latest);
	const verdict = $derived.by(() => {
		if (!latest) return null;
		const compatibility = savesStore.compatibilityOf(latest);
		if (!compatibility)
			return {
				text: t('loadOrder.lastSave.none'),
				color: NO_VERDICT_COLOR,
			};
		const color = VERDICT_MARKS[compatibility.verdict].color;
		switch (compatibility.verdict) {
			case 'ok':
				return { text: t('loadOrder.lastSave.ok'), color };
			case 'order':
				return { text: t('loadOrder.lastSave.order'), color };
			case 'bad':
				return {
					text: t('loadOrder.lastSave.bad', {
						count: compatibility.changeCount,
					}),
					color,
				};
		}
	});

	function open(): void {
		if (!latest) return;
		savesStore.selectedId = latest.id;
		void goto('/saves');
	}
</script>

{#if latest && verdict}
	<button
		type="button"
		class="ml-2 hidden h-8 max-w-96 min-w-0 cursor-pointer items-center gap-2 rounded-md px-2.5 text-left hover:bg-fill-1 min-[1600px]:flex"
		onclick={open}
	>
		<span
			class="shrink-0 text-2xs font-semibold text-muted-foreground uppercase"
		>
			{t('loadOrder.lastSave.label')}
		</span>
		<b class="min-w-0 truncate text-sm font-semibold text-foreground">
			{latest.file_name}
		</b>
		<span class="shrink-0 text-xs {verdict.color}">{verdict.text}</span>
	</button>
{/if}
