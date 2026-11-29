import { Link } from '@tanstack/react-router'
import { useI18n } from '../i18n'
import { searchFor } from './focus'
import { TeamPages } from './TeamPages'
import type { Area, ChartAreas } from './areas'
import { PersonCard } from './PersonCard'
import '../i18n/areas/org'
import '../i18n/areas/chart'

interface Props {
  /** The org the unit is of: a click on its name focuses it in that org's chart. */
  org: string
  /** The unit the chart is focused on: its name is where the viewer is and not a link, and a team's own pages are said on it. */
  focused?: string | undefined
  area: Area
  chart: ChartAreas
  /** The label of each member, to say who they report to and who heads a unit. */
  labels: ReadonlyMap<string, string>
  reportsTo: ReadonlyMap<string, string>
  folded: ReadonlySet<string>
  onToggle: (unit: string) => void
}

/** A unit as an area of the chart: its header (always saying what it holds and what waits in it, folded or not), then its cards and the areas of the units in it. */
export function UnitArea({ org, focused, area, chart, labels, reportsTo, folded, onToggle }: Props) {
  const { t } = useI18n()
  const { unit } = area
  if (unit === undefined) return null
  // The unit the chart is rooted at is always open and cannot be folded: a root with nothing under it would be a chart of nothing.
  const isRoot = unit.id === focused
  const isFolded = folded.has(area.id) && !isRoot
  const head = chart.headOf(area)
  const canFold = chart.foldable.includes(area.id) && !isRoot
  const runtimeLead = unit.runtimeLead
  const runtimeName = runtimeLead === undefined ? undefined : (runtimeLead.party === undefined ? undefined : labels.get(runtimeLead.party)) ?? runtimeLead.name
  return (
    <section className={`pc-area${unit.team === undefined ? ' is-department' : ' is-team'}${isFolded ? ' is-folded' : ''}`} aria-label={unit.label}>
      <div className="pc-head" data-anchor={`head:${area.id}`}>
        <span className="pc-kind">{unit.team === undefined ? t.org.kinds.department : t.org.kinds.team}</span>
        <span className="pc-titleline">
          {canFold ? (
            <button type="button" className="pc-toggle" aria-expanded={!isFolded} aria-label={isFolded ? t.chart.unfold(unit.label) : t.chart.fold(unit.label)} onClick={() => onToggle(area.id)}>
              <span className="pc-chevron" aria-hidden="true" />
            </button>
          ) : null}
          {isRoot ? (
            <span className="pc-label" aria-current="page">{unit.label}</span>
          ) : (
            <Link className="pc-label pc-focus" to="/org" search={searchFor(org, { unit: unit.id })}>{unit.label}</Link>
          )}
        </span>
        <span className="pc-sub">{head === undefined ? t.chart.noHead : t.chart.head(t.chart.roles[unit.team === undefined ? 'department' : 'team'], head.label)}</span>
        <span className="pc-sub">{t.chart.holds(unit.holds.people, unit.holds.agents)}</span>
        {unit.waiting === undefined ? null : <span className="pc-waiting">{t.chart.waiting(unit.waiting)}</span>}
        {runtimeName === undefined ? null : <span className="pc-runtime">{t.chart.runtimeLead(runtimeName)}</span>}
        {isRoot && unit.team !== undefined ? <TeamPages org={org} team={unit.id} /> : null}
      </div>
      {isFolded ? null : (
        <div className="pc-body">
          {area.cards.length === 0 ? null : (
            <ul className="pc-cards">
              {area.cards.map((card) => (
                <PersonCard key={card.key} org={org} card={card} reportsTo={reportsTo.get(card.member.id)} />
              ))}
            </ul>
          )}
          {area.children.length === 0 ? null : (
            <div className="pc-areas">
              {area.children.map((child) => (
                <UnitArea key={child.id} org={org} focused={focused} area={child} chart={chart} labels={labels} reportsTo={reportsTo} folded={folded} onToggle={onToggle} />
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  )
}
