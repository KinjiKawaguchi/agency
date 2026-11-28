import { useI18n } from '../i18n'
import type { Area, ChartAreas } from './areas'
import { PersonCard } from './PersonCard'
import '../i18n/areas/org'
import '../i18n/areas/chart'

interface Props {
  area: Area
  chart: ChartAreas
  /** The label of each member, to say who they report to and who heads a unit. */
  labels: ReadonlyMap<string, string>
  reportsTo: ReadonlyMap<string, string>
  folded: ReadonlySet<string>
  onToggle: (unit: string) => void
}

/** A unit as an area of the chart: its header (always saying what it holds and what waits in it, folded or not), then its cards and the areas of the units in it. */
export function UnitArea({ area, chart, labels, reportsTo, folded, onToggle }: Props) {
  const { t } = useI18n()
  const { unit } = area
  if (unit === undefined) return null
  const isFolded = folded.has(area.id)
  const head = chart.headOf(area)
  const canFold = chart.foldable.includes(area.id)
  const runtimeLead = unit.runtimeLead
  const runtimeName = runtimeLead === undefined ? undefined : (runtimeLead.party === undefined ? undefined : labels.get(runtimeLead.party)) ?? runtimeLead.name
  return (
    <section className={`pc-area${unit.team === undefined ? ' is-department' : ' is-team'}${isFolded ? ' is-folded' : ''}`} aria-label={unit.label}>
      <div className="pc-head" data-anchor={`head:${area.id}`}>
        <span className="pc-kind">{unit.team === undefined ? t.org.kinds.department : t.org.kinds.team}</span>
        {canFold ? (
          <button type="button" className="pc-toggle" aria-expanded={!isFolded} aria-label={isFolded ? t.chart.unfold(unit.label) : t.chart.fold(unit.label)} onClick={() => onToggle(area.id)}>
            <span className="pc-chevron" aria-hidden="true" />
            <span className="pc-label">{unit.label}</span>
          </button>
        ) : (
          <span className="pc-label">{unit.label}</span>
        )}
        <span className="pc-sub">{head === undefined ? t.chart.noHead : t.chart.head(t.chart.roles[unit.team === undefined ? 'department' : 'team'], head.label)}</span>
        <span className="pc-sub">{t.chart.holds(unit.holds.people, unit.holds.agents)}</span>
        {unit.waiting === undefined ? null : <span className="pc-waiting">{t.chart.waiting(unit.waiting)}</span>}
        {runtimeName === undefined ? null : <span className="pc-runtime">{t.chart.runtimeLead(runtimeName)}</span>}
      </div>
      {isFolded ? null : (
        <div className="pc-body">
          {area.cards.length === 0 ? null : (
            <ul className="pc-cards">
              {area.cards.map((card) => (
                <PersonCard key={card.key} card={card} reportsTo={reportsTo.get(card.member.id)} />
              ))}
            </ul>
          )}
          {area.children.length === 0 ? null : (
            <div className="pc-areas">
              {area.children.map((child) => (
                <UnitArea key={child.id} area={child} chart={chart} labels={labels} reportsTo={reportsTo} folded={folded} onToggle={onToggle} />
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  )
}
