import type { KpiSeries } from '../../../api/outcomesApi'
import { useI18n } from '../../../i18n'
import '../../../i18n/areas/unitPlugins'

/** Why the plugin a KPI takes its numbers from has none to give now, in the words of a plugin's panel; nothing otherwise. */
export function KpiGap({ series }: { series: KpiSeries }) {
  const { t } = useI18n()
  const words = t.unitPlugins.panel
  const why = series.unread ? words.unread : series.uncounted === undefined ? undefined : words.uncounted[series.uncounted]
  return why === undefined ? null : <p className="muted">{words.kind}: {why}</p>
}
