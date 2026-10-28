import { t } from '@/lib/i18n';
import type { Enrichment } from '@/lib/store';

export function enrichmentLabel(enrichment: Enrichment): string {
	switch (enrichment.step) {
		case 'times':
			return t('header.enrich.times');
		case 'index':
		case 'hash':
			return t(`header.enrich.${enrichment.step}`, {
				done: enrichment.done,
				total: enrichment.total,
			});
		case 'details':
			return t('header.enrich.progress', {
				done: enrichment.done,
				total: enrichment.total,
			});
	}
}
