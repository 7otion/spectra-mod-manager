<script lang="ts" module>
	import type { LucideIcon } from '@lucide/svelte';
	import ArrowDownUpIcon from '@lucide/svelte/icons/arrow-down-up';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import type { Compatibility } from '@/lib/store';

	type VerdictMark = { icon: LucideIcon; color: string };

	export const VERDICT_MARKS: Record<Compatibility['verdict'], VerdictMark> =
		{
			ok: { icon: CircleCheckIcon, color: 'text-status-ok' },
			order: { icon: ArrowDownUpIcon, color: 'text-status-win' },
			bad: { icon: TriangleAlertIcon, color: 'text-status-lose' },
		};
	export const NO_VERDICT_COLOR = 'text-muted-foreground';
</script>

<script lang="ts">
	import { cn } from '@/lib/utils';

	type Props = {
		verdict: Compatibility['verdict'] | null;
		text: string;
	};

	let { verdict, text }: Props = $props();
</script>

{#if verdict}
	{@const verdictMark = VERDICT_MARKS[verdict]}
	<span class={cn('inline-flex items-center gap-1.5', verdictMark.color)}>
		<verdictMark.icon class="size-3.5" />
		{text}
	</span>
{:else}
	<span class={cn('inline-flex items-center gap-1.5', NO_VERDICT_COLOR)}>
		<span class="size-[7px] rotate-45 border border-muted-foreground"
		></span>
		{text}
	</span>
{/if}
