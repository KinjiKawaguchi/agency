import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { NoticeList, NoticeThings } from '@/shared/ui/notice-list'
import { formatGoalValue } from './format'
import type { HeldTarget } from './heldTargets'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitTargetEditor'

/** The id of the line that says a change of the KPI's target waits, which the card's Edit points at. */
export const heldLineId = (kpi: string): string => `target-held-${kpi}`
/** The id of what is said once under the list of many: where they are signed. */
const WHERE_ID = 'target-held-where'
/** The ids that say of a KPI why its target cannot be changed now, and where that is signed. */
export const heldBy = (kpi: string): string => `${heldLineId(kpi)} ${WHERE_ID}`

interface Props {
  held: readonly HeldTarget[]
  chart: OrgChart
  unit: string
  findKpi: (id: string) => Kpi | undefined
}

/** Each change in words: its KPI, what it asks, and what the target stays until it is signed (the signed target the chart shows, or that there is none). */
function useHeldSaid({ held, chart, unit, findKpi }: Props) {
  const { t, locale, fmt } = useI18n()
  const text = t.unitTargetEditor
  const show = (kpi: Kpi | undefined, value: string): string => (kpi === undefined ? value : formatGoalValue(Number(value), kpi, locale, t.durationUnits))
  const targets = chart.units.find((one) => one.id === unit)?.targets
  return held.map((change) => {
    const kpi = findKpi(change.kpi)
    const label = kpi === undefined ? change.kpi : kpi.label
    const signed = targets?.find((target) => target.kpi === change.kpi)
    const asked = change.kind === 'clearTarget' || change.value === undefined || change.by === undefined ? undefined : { value: show(kpi, change.value), by: fmt.calendarDate(change.by) }
    return {
      key: change.id,
      id: heldLineId(change.kpi),
      label,
      value: asked?.value,
      asks: change.kind === 'clearTarget' ? text.waitingRemoving(label) : asked === undefined ? text.waitingUnknown : text.waitingSetting(label, asked.value, asked.by),
      until: signed === undefined ? text.staysUnset : text.stays(show(kpi, signed.value)),
    }
  })
}

/** What waits for the root key's signature, in one line whatever the number of changes, with where to sign. The asked target is never drawn as made. */
export function TargetNotices(props: Props) {
  const { t, locale } = useI18n()
  const text = t.unitTargetEditor
  const lines = useHeldSaid(props)
  const [only] = lines
  if (only === undefined) return null
  if (lines.length === 1) {
    return (
      <div id={only.id} className="unit-goal-waiting" role="status">
        <p>{only.asks}{locale === 'ja' ? '' : ' '}{only.until}</p>
        <p>{text.inInbox}</p>
      </div>
    )
  }
  const said = text.waitingMany(lines.length)
  const things = lines.map(({ key, id, label, value, asks, until }) => ({ key, name: label, at: value, why: <span id={id} className="unit-goal-held"><span>{asks}</span> <span>{until}</span></span> }))
  return (
    <div className="unit-goal-waiting is-many" role="status">
      <NoticeList said={said} label={said} isTrouble={false} foot={<span id={WHERE_ID}>{text.inInbox}</span>}><NoticeThings things={things} /></NoticeList>
    </div>
  )
}
