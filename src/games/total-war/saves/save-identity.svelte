<script lang="ts">
	import { convertFileSrc } from '@tauri-apps/api/core';
	import FlameIcon from '@lucide/svelte/icons/flame';
	import HourglassIcon from '@lucide/svelte/icons/hourglass';
	import InfoIcon from '@lucide/svelte/icons/info';
	import ShieldIcon from '@lucide/svelte/icons/shield';
	import SunIcon from '@lucide/svelte/icons/sun';
	import UserIcon from '@lucide/svelte/icons/user';

	import { t } from '@/lib/i18n';
	import type { Save } from '@/lib/models';
	import { cn } from '@/lib/utils';

	import { campaignOf, difficultyOf } from './total-war-saves-store.svelte';

	type Props = {
		save: Save;
	};

	let { save }: Props = $props();

	const CHIP =
		'inline-flex h-5 items-center gap-1 rounded-full bg-fill-2 px-[7px] text-xs font-bold text-foreground-2';

	const details = $derived(campaignOf(save));
	const difficulty = $derived(difficultyOf(save));
	const portrait = $derived(
		details?.portrait ? convertFileSrc(details.portrait) : null
	);
	const flag = $derived(details?.flag ? convertFileSrc(details.flag) : null);
	const hasImages = $derived(
		!details || (portrait !== null && flag !== null)
	);
	const subtitle = $derived.by(() => {
		if (!details) return t('saves.identity.fileName');
		if (!hasImages && !details.race)
			return t('saves.identity.fromMod', { campaign: details.campaign });
		return [details.race, details.campaign].filter(Boolean).join(' · ');
	});
</script>

<div class="relative flex shrink-0 items-end gap-3.5">
	{#if flag}
		<img
			src={flag}
			alt=""
			class="pointer-events-none absolute top-0 right-0 size-24 object-contain drop-shadow-[0_6px_14px_rgba(0,0,0,0.6)]"
		/>
	{/if}
	{#if portrait}
		<img
			src={portrait}
			alt=""
			width="85"
			height="115"
			class="shrink-0 rounded-md shadow-[0_0_0_1px_rgba(255,255,255,0.1),0_8px_18px_rgba(0,0,0,0.5)]"
		/>
	{:else}
		<span
			class="grid h-[115px] w-[85px] shrink-0 place-items-center rounded-md bg-fill-1 text-quiet-2 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08)]"
		>
			<UserIcon class="size-5" />
		</span>
	{/if}
	<div class="relative z-1 flex min-w-0 flex-col gap-0.5 pr-26">
		{#if details && !flag}
			<span
				class="mb-1 grid size-10 place-items-center rounded-lg bg-fill-1 text-quiet-2 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08)]"
			>
				<ShieldIcon class="size-4" />
			</span>
		{/if}
		{#if details?.faction}
			<h2
				class="m-0 font-blackletter text-[33px] leading-[1.05] font-medium break-words"
			>
				{details.faction}
			</h2>
		{:else}
			<h2 class="m-0 font-mono text-xl font-medium break-all">
				{details?.faction_key ?? save.file_name}
			</h2>
		{/if}
		<p class="m-0 text-sm text-detail-soft">{subtitle}</p>
		{#if details}
			<div class="mt-1.5 flex flex-wrap items-center gap-2">
				<span class="text-[20px] font-bold">
					{t('saves.identity.turn', { turn: details.turn })}
				</span>
				<span
					class="inline-flex items-center gap-1.5 text-md text-detail-soft"
				>
					<SunIcon class="size-3.5" />
					{details.season}
				</span>
				{#if details.is_ironman}
					<span class={CHIP}>
						<ShieldIcon class="size-3.5" />
						{t('saves.identity.ironman')}
					</span>
				{/if}
				{#if difficulty === undefined}
					<span
						class={cn(CHIP, 'min-w-21.5')}
						aria-busy="true"
						title={t('saves.identity.readingDifficultyTitle')}
					>
						<FlameIcon class="size-3.5" />
						<i
							class="inline-block h-[9px] w-13.5 animate-pulse rounded-sm bg-fill-3"
						></i>
					</span>
				{:else if difficulty}
					<span class={CHIP}>
						<FlameIcon class="size-3.5" />
						{difficulty}
					</span>
				{/if}
			</div>
		{/if}
	</div>
</div>

{#if details && difficulty === undefined}
	<p class="m-0 -mt-0.5 flex items-center gap-1.5 text-sm text-quiet-1">
		<HourglassIcon class="size-3.5" />
		{t('saves.identity.readingDifficulty')}
	</p>
{/if}
{#if details && !hasImages}
	<p class="m-0 -mt-0.5 flex items-center gap-1.5 text-sm text-quiet-1">
		<InfoIcon class="size-3.5 shrink-0" />
		{t('saves.identity.noImages')}
	</p>
{/if}
