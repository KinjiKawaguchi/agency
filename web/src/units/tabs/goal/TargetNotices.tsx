import type { Kpi } from '../../../../../bindings/Kpi'
import type { OrgChart } from '../../../api/clientApi'
import { useI18n } from '../../../i18n'
import { formatKpiValue } from '../../../outcomes/format'
import type { HeldTarget } from './heldTargets'
import '../../../i18n/areas/durationUnits'
import '../../../i18n/areas/unitTargetEditor'

/** The id of the line that says a change of the KPI's target waits, which the card's Edit points at. */
export const heldLineId = (kpi: string): string => `target-held-${kpi}`

interface Props {
  held: readonly HeldTarget[]
  chart: OrgChart
  unit: string
  findKpi: (id: string) => Kpi | undefined
}

/**
 * What waits for the root key's signature, one line for each change: what it asks, and what the target stays until it is signed (the signed target the chart shows, or that
 * there is none), with where to sign. The asked target is never drawn as made.
 */
export function TargetNotices({ held, chart, unit, findKpi }: Props) {
  const { t, locale, fmt } = useI18n()
  const text = t.unitTargetEditor
  const separator = locale === 'ja' ? '' : ' '
  const show = (kpi: Kpi | undefined, value: string): string => (kpi === undefined ? value : formatKpiValue(Number(value), kpi, locale, t.durationUnits))
  const targets = chart.units.find((one) => one.id === unit)?.targets
  return (
    <>
      {held.map((change) => {
        const kpi = findKpi(change.kpi)
        const label = kpi === undefined ? change.kpi : kpi.label
        const signed = targets?.find((target) => target.kpi === change.kpi)
        const asks = change.kind === 'clearTarget' ? text.waitingRemoving(label)
          : change.value === undefined || change.by === undefined ? text.waitingUnknown : text.waitingSetting(label, show(kpi, change.value), fmt.calendarDate(change.by))
        return (
          <div key={change.id} id={heldLineId(change.kpi)} className="unit-goal-waiting" role="status">
            <p>{asks}{separator}{signed === undefined ? text.staysUnset : text.stays(show(kpi, signed.value))}</p>
            <p>{text.inInbox}</p>
          </div>
        )
      })}
    </>
  )
}
