<script lang="ts">
	import CircleXIcon from '@lucide/svelte/icons/circle-x';
	import ClockIcon from '@lucide/svelte/icons/clock';
	import FileIcon from '@lucide/svelte/icons/file';
	import HistoryIcon from '@lucide/svelte/icons/history';
	import MapPinIcon from '@lucide/svelte/icons/map-pin';
	import PackageIcon from '@lucide/svelte/icons/package';
	import SaveIcon from '@lucide/svelte/icons/save';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import SaveVerdict from '@/components/save-verdict.svelte';

	import { formatDate, formatSize, t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import type { MessageValues } from '@/lib/i18n/messages';
	import type { Save } from '@/lib/models';
	import { ProfilesStore, SavesStore } from '@/lib/store';

	import SaveCard from './save-card.svelte';
	import SaveIdentity from './save-identity.svelte';
	import SaveLaunchActions from './save-launch-actions.svelte';
	import SaveModLists from './save-mod-lists.svelte';
	import { campaignOf } from './total-war-saves-store.svelte';

	type Props = {
		save: Save;
	};

	let { save }: Props = $props();

	const SHOWN_REGIONS = 3;
	const NOTE =
		'm-0 flex items-start gap-2 rounded-lg border border-card-div bg-card-2 px-3 py-[9px] text-sm leading-[1.45] text-foreground-2';

	const profilesStore = ProfilesStore.get();
	const savesStore = SavesStore.get();

	const details = $derived(save.details);
	const regions = $derived(campaignOf(save)?.regions ?? []);
	const compatibility = $derived(savesStore.compatibilityOf(save));
	const profileName = $derived(profilesStore.active?.name ?? '');
	const isOldVersion = $derived(
		!!details?.game_version &&
			!!savesStore.gameVersion &&
			details.game_version !== savesStore.gameVersion
	);
	const regionNames = $derived.by(() => {
		if (regions.length <= SHOWN_REGIONS + 1) return regions.join(', ');
		return t('saves.identity.regionsMore', {
			names: regions.slice(0, SHOWN_REGIONS).join(', '),
			count: regions.length - SHOWN_REGIONS,
		});
	});
	const verdict = $derived.by(
		(): { key: MessageKey; values: MessageValues } => {
			switch (compatibility?.verdict) {
				case 'ok':
					return {
						key: 'saves.details.verdictOk',
						values: {
							profile: profileName,
							count: compatibility.wanted.length,
						},
					};
				case 'order':
					return {
						key: 'saves.details.verdictOrder',
						values: {
							profile: profileName,
							count: compatibility.moved.length,
						},
					};
				default:
					return {
						key: 'saves.details.verdictBad',
						values: {
							profile: profileName,
							missing: t('saves.details.missingCount', {
								count: compatibility?.missing.length ?? 0,
							}),
							extra: compatibility?.extra.length ?? 0,
							moved: compatibility?.moved.length ?? 0,
						},
					};
			}
		}
	);
	const chipText = $derived.by(() => {
		switch (compatibility?.verdict) {
			case 'ok':
				return t('saves.compat.ok');
			case 'order':
				return t('saves.compat.order');
			case 'bad':
				return t('saves.compat.bad', {
					count: compatibility.changeCount,
				});
			default:
				return t('saves.compat.none');
		}
	});
</script>

{#snippet bold(text: string)}
	<b class="font-semibold text-foreground">{text}</b>
{/snippet}

{#snippet fact(icon: typeof SaveIcon, label: string, value: string)}
	{@const Icon = icon}
	<div class="min-w-0 [&+&]:border-l [&+&]:border-card-div [&+&]:pl-3.5">
		<dt
			class="mb-0.5 flex items-center gap-1.5 text-xs font-semibold text-label-soft"
		>
			<Icon class="size-3.5" />
			{label}
		</dt>
		<dd class="m-0 truncate text-md font-semibold text-foreground">
			{value}
		</dd>
	</div>
{/snippet}

<div class="flex min-h-0 min-w-0 flex-1 flex-col gap-4">
	<SaveCard class="shrink-0">
		<div class="flex flex-col gap-2.5 p-3.5">
			<SaveIdentity {save} />

			{#if regions.length}
				<p class="m-0 flex items-baseline gap-2 text-sm leading-[1.45]">
					<MapPinIcon
						class="size-3.5 shrink-0 self-center text-quiet-1"
					/>
					<b class="whitespace-nowrap text-foreground">
						{t('saves.identity.regions', {
							count: regions.length,
						})}
					</b>
					<span class="truncate text-detail-soft">{regionNames}</span>
				</p>
			{/if}

			{#if isOldVersion && details}
				<p
					class="m-0 flex items-start gap-2 rounded-lg border border-status-warn/22 bg-status-warn/10 px-3 py-[9px] text-sm leading-[1.45] text-[color-mix(in_srgb,var(--st-warn)_80%,white)]"
				>
					<TriangleAlertIcon class="mt-0.5 size-3.5 shrink-0" />
					<span>
						<b class="text-status-warn">
							{t('saves.identity.savedOn', {
								version: details.game_version,
							})}
						</b>{t('saves.identity.versionNow', {
							version: savesStore.gameVersion ?? '',
						})}
					</span>
				</p>
			{/if}
		</div>
		<div class="h-px bg-card-div"></div>
		<dl class="m-0 grid grid-cols-3 gap-x-4.5 gap-y-2.5 px-3.5 py-3">
			{#if details}
				{@render fact(
					SaveIcon,
					t('saves.facts.save'),
					details.save_name
				)}
				{@render fact(
					ClockIcon,
					t('saves.facts.savedByGame'),
					formatDate(save.savedAt, 'dateTime')
				)}
				{@render fact(
					FileIcon,
					t('saves.facts.size'),
					formatSize(save.size_bytes)
				)}
			{:else}
				{@render fact(
					ClockIcon,
					t('saves.facts.fileDate'),
					formatDate(save.modified_at, 'dateTime')
				)}
				{@render fact(
					FileIcon,
					t('saves.facts.size'),
					formatSize(save.size_bytes)
				)}
				{@render fact(
					PackageIcon,
					t('saves.facts.gameVersion'),
					t('saves.facts.unknown')
				)}
			{/if}
		</dl>
	</SaveCard>

	<SaveCard class="flex-1 overflow-hidden">
		<div class="flex shrink-0 flex-col gap-2.5 px-3.5 py-3">
			{#if !details && compatibility?.launch}
				<p class={NOTE}>
					<HistoryIcon
						class="mt-0.5 size-3.5 shrink-0 text-quiet-1"
					/>
					<span>
						<Message
							key="saves.details.launchRecord"
							values={{
								recorded: t('saves.details.recorded'),
								when: formatDate(
									compatibility.launch.started_at,
									'dateTime'
								),
							}}
						>
							{#snippet value(text, name)}
								{#if name === 'recorded'}{@render bold(
										text
									)}{:else}{text}{/if}
							{/snippet}
						</Message>
					</span>
				</p>
			{/if}
			{#if compatibility}
				<p
					class="m-0 flex items-center gap-2.5 text-md leading-normal text-foreground-2"
				>
					<SaveVerdict
						verdict={compatibility.verdict}
						text={chipText}
						size="lg"
					/>
					<span>
						<Message key={verdict.key} values={verdict.values}>
							{#snippet value(text, name)}
								{#if name === 'profile' || name === 'missing'}{@render bold(
										text
									)}{:else}{text}{/if}
							{/snippet}
						</Message>
					</span>
				</p>
			{:else}
				<p class={NOTE}>
					<CircleXIcon
						class="mt-0.5 size-3.5 shrink-0 text-quiet-1"
					/>
					<span
						>{t('saves.details.noRecord', {
							save: save.file_name,
						})}</span
					>
				</p>
			{/if}
		</div>
		{#if compatibility}
			{#key save.id}
				<SaveModLists {save} {compatibility} />
			{/key}
		{/if}
	</SaveCard>

	<SaveCard class="shrink-0">
		<SaveLaunchActions {save} {compatibility} />
	</SaveCard>
</div>
