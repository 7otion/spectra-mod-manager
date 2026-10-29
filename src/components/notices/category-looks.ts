import {
	ARROW_UP_DOWN,
	CIRCLE_ALERT,
	CIRCLE_ARROW_UP,
	COPY,
	PUZZLE,
	REFRESH_CW,
	UNLINK,
	type IconNode,
} from '@/lib/mod-table/row-icons.svelte';
import type { NoticeCategory } from '@/lib/store';

export type NoticeCategoryLook = {
	icon: IconNode;
	color: string;
};

export const NOTICE_CATEGORY_LOOKS: Record<NoticeCategory, NoticeCategoryLook> =
	{
		missing: { icon: UNLINK, color: 'var(--st-missing)' },
		inactive: { icon: PUZZLE, color: 'var(--st-warn)' },
		broken: { icon: CIRCLE_ALERT, color: 'var(--st-missing)' },
		order: { icon: ARROW_UP_DOWN, color: 'var(--st-lose)' },
		duplicate: { icon: COPY, color: 'var(--st-lose)' },
		nexus: { icon: CIRCLE_ARROW_UP, color: 'var(--st-dep)' },
		steam: { icon: REFRESH_CW, color: 'var(--st-update)' },
	};
