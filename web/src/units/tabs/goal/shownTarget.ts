import type { Kpi } from '../../../../../bindings/Kpi'
import { useI18n } from '../../../i18n'
import { formatKpiValue } from '../../../outcomes/format'
import '../../../i18n/areas/durationUnits'

/** A target's figure in its KPI's unit. The definition holds it as a decimal text of at most 21 digits; a screen shows it as a number, which is exact to about 15 significant digits and rounded after them. */
export function useShownTarget(kpi: Kpi): (value: string) => string {
  const { t, locale } = useI18n()
  return (value) => formatKpiValue(Number(value), kpi, locale, t.durationUnits)
}
