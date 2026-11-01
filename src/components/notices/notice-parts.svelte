<script lang="ts" module>
	import EyeIcon from '@lucide/svelte/icons/eye';
	import EyeOffIcon from '@lucide/svelte/icons/eye-off';
	import LibraryIcon from '@lucide/svelte/icons/library';
	import ListOrderedIcon from '@lucide/svelte/icons/list-ordered';

	import { Button } from '@/components/ui/button';

	import { formatDate, problemText, t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import Message from '@/lib/i18n/message.svelte';
	import { icon } from '@/lib/mod-table/row-icons.svelte';
	import {
		NoticesStore,
		type InactiveNotice,
		type Notice,
		type NoticeCategory,
		type NoticeScope,
	} from '@/lib/store';

	import { NOTICE_CATEGORY_LOOKS } from './category-looks';

	export {
		categoryIcon,
		ignoreButton,
		reason,
		scopeChip,
		stopIgnoringButton,
	};

	function inactiveReasonKey(notice: InactiveNotice): MessageKey {
		if (notice.requirements.length > 1)
			return 'notices.reason.inactiveMore';
		return notice.requirements[0].slot
			? 'notices.reason.inactiveOff'
			: 'notices.reason.inactiveNotInProfile';
	}
</script>

{#snippet categoryIcon(category: NoticeCategory, className: string)}
	{@render icon(NOTICE_CATEGORY_LOOKS[category].icon, className)}
{/snippet}

{#snippet scopeChip(scope: NoticeScope)}
	<span
		class="inline-flex h-5 shrink-0 items-center gap-1 rounded-full bg-fill-1 px-2 text-2xs font-semibold whitespace-nowrap text-muted-foreground"
	>
		{#if scope === 'library'}
			<LibraryIcon class="size-3" />
			{t('notices.scope.library')}
		{:else}
			<ListOrderedIcon class="size-3" />
			{t('notices.scope.profile')}
		{/if}
	</span>
{/snippet}

{#snippet stopIgnoringButton(notice: Notice)}
	<Button
		variant="secondary"
		size="xs-tall"
		onclick={() => NoticesStore.get().unignore(notice)}
	>
		<EyeIcon />
		{t('notices.actions.stopIgnoring')}
	</Button>
{/snippet}

{#snippet ignoreButton(notice: Notice)}
	<Button
		variant="ghost"
		size="xs-tall"
		class="text-muted-foreground opacity-0 group-focus-within/entry:opacity-100 group-hover/entry:opacity-100"
		onclick={() => NoticesStore.get().ignore(notice)}
	>
		<EyeOffIcon />
		{t('notices.actions.ignore')}
	</Button>
{/snippet}

{#snippet bold(text: string)}
	<b class="font-semibold text-foreground">{text}</b>
{/snippet}

{#snippet reason(notice: Notice)}
	{#if notice.category === 'missing'}
		<Message
			key="notices.reason.missing"
			values={{
				title: NoticesStore.requirementTitle(notice.requirement),
			}}
		>
			{#snippet value(text)}
				{@render bold(text)}
			{/snippet}
		</Message>
	{:else if notice.category === 'inactive'}
		{@const [first] = notice.requirements}
		<Message
			key={inactiveReasonKey(notice)}
			values={{
				title: first.mod.displayTitle,
				count: notice.requirements.length - 1,
			}}
		>
			{#snippet value(text)}
				{@render bold(text)}
			{/snippet}
		</Message>
	{:else if notice.category === 'broken'}
		<span class="text-[13px]">
			{t(
				notice.mod.isMissing
					? 'notices.reason.gone'
					: 'notices.reason.broken',
				{ problem: problemText(notice.problem) }
			)}
		</span>
	{:else if notice.category === 'order'}
		<Message
			key="notices.reason.order"
			values={{
				title: notice.requirement.displayTitle,
				number: t('notices.number', {
					number: notice.requirementNumber,
				}),
			}}
		>
			{#snippet value(text, name)}
				{#if name === 'number'}
					<span class="font-mono text-foreground-2">{text}</span>
				{:else}
					{@render bold(text)}
				{/if}
			{/snippet}
		</Message>
	{:else if notice.category === 'duplicate'}
		<Message
			key="notices.reason.duplicate"
			values={{
				name: notice.name,
				count: notice.slots.length,
				numbers: notice.slots
					.map((slot) => t('notices.number', { number: slot.number }))
					.join(', '),
			}}
		>
			{#snippet value(text, name)}
				{#if name === 'numbers'}
					<span class="font-mono text-foreground-2">{text}</span>
				{:else}
					{@render bold(text)}
				{/if}
			{/snippet}
		</Message>
	{:else if notice.category === 'nexus'}
		{t('notices.reason.nexus', {
			version: notice.version ?? '?',
			installed: notice.installedVersion ?? '?',
		})}
	{:else}
		{t('notices.reason.steam', {
			when: formatDate(notice.updatedAt, 'when'),
		})}
	{/if}
{/snippet}
