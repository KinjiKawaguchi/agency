import type { KpiSeries } from '@/api/outcomesApi'
import type { Messages } from '@/i18n/en'

/**
 * Why the plugin a KPI takes its numbers from has none to give now, in the words of a plugin's panel; nothing otherwise.
 * The card gives the words: it has imported their area, which an import here would put into the chunk the two tabs share.
 */
export function KpiGap({ series, words }: { series: Pick<KpiSeries, 'unread' | 'uncounted'>; words: Messages['unitPlugins']['panel'] }) {
  const why = series.unread ? words.unread : series.uncounted === undefined ? undefined : words.uncounted[series.uncounted]
  return why === undefined ? null : <p className="muted">{words.kind}: {why}</p>
}
