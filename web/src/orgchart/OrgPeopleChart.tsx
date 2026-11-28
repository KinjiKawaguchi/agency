import { useCallback, useMemo, useState } from 'react'
import type { OrgChart } from '../api/clientApi'
import { useI18n } from '../i18n'
import { OrgChartViewer } from '../org/OrgChartViewer'
import { areaOfUnit, buildAreas, type ChartAreas } from './areas'
import { useFolding, type Folding } from './foldState'
import { PersonCard } from './PersonCard'
import { ReportLines } from './ReportLines'
import { UnitArea } from './UnitArea'
import './orgchart.css'
import '../i18n/areas/org'
import '../i18n/areas/chart'

/** What one org's chart is drawn from: the areas worked out of the node's answer, and which of its units the viewer folded. */
export function usePeopleChart(answer: OrgChart): { areas: ChartAreas; folding: Folding } {
  const areas = useMemo(() => buildAreas(answer), [answer])
  const folding = useFolding(answer.org, areas.foldable)
  return { areas, folding }
}

/** "Fold all" and "Unfold all" of one org's chart. */
export function FoldButtons({ areas, folding }: { areas: ChartAreas; folding: Folding }) {
  const { t } = useI18n()
  const { folded, foldAll, unfoldAll } = folding
  return (
    <div className="pc-fold" role="group" aria-label={t.chart.folding}>
      <button type="button" className="btn small" disabled={areas.foldable.every((id) => folded.has(id))} onClick={foldAll}>{t.chart.foldAll}</button>
      <button type="button" className="btn small" disabled={folded.size === 0} onClick={unfoldAll}>{t.chart.unfoldAll}</button>
    </div>
  )
}

interface BodyProps {
  answer: OrgChart
  areas: ChartAreas
  folding: Folding
  /** What names the chart to a screen reader; the org chart's, unless it is one of several orgs' on a page. */
  label?: string
  /** The unit the chart is rooted at, by its id; the org itself when none. */
  focus?: string | undefined
}

interface TopProps {
  answer: OrgChart
  areas: ChartAreas
  labels: ReadonlyMap<string, string>
  reportsTo: ReadonlyMap<string, string>
  folded: ReadonlySet<string>
  onToggle: (unit: string) => void
}

/** The org as the root of its chart: its own box, its own cards (the org's head, then the people in no unit), and its units as areas. */
function OrgTop({ answer, areas: chart, labels, reportsTo, folded, onToggle }: TopProps) {
  const { t } = useI18n()
  const isEmpty = chart.root.cards.length === 0 && chart.root.children.length === 0
  return (
    <div className="pc-org">
      <div className="pc-head pc-orghead">
        <span className="pc-kind">{t.org.kinds.organization}</span>
        <span className="pc-label">{answer.label}</span>
      </div>
      {isEmpty ? (
        <p className="empty">{t.chart.empty}</p>
      ) : (
        <div className="pc-body">
          {chart.root.cards.length === 0 ? null : (
            <ul className="pc-cards">
              {chart.root.cards.map((card) => (
                <PersonCard key={card.key} org={answer.org} card={card} reportsTo={reportsTo.get(card.member.id)} />
              ))}
            </ul>
          )}
          <div className="pc-areas">
            {chart.root.children.map((area) => (
              <UnitArea key={area.id} org={answer.org} area={area} chart={chart} labels={labels} reportsTo={reportsTo} folded={folded} onToggle={onToggle} />
            ))}
          </div>
        </div>
      )}
    </div>
  )
}

/** One org's chart as areas, rooted at the org or at a unit of it, with the lines "reports to" over them. */
export function OrgPeopleBody({ answer, areas: chart, folding, label, focus }: BodyProps) {
  const { t } = useI18n()
  // The lines are drawn from where the chart's boxes are, so they need the chart itself once it is on the page: a ref would not say so.
  const [root, setRoot] = useState<HTMLDivElement | null>(null)
  const labels = useMemo(() => new Map(answer.members.map((member) => [member.id, member.label])), [answer])
  const reportsTo = useMemo(() => new Map(answer.members.flatMap((member) => (member.reportsTo === undefined ? [] : [[member.id, labels.get(member.reportsTo) ?? member.reportsTo] as const]))), [answer, labels])
  const { folded, toggle } = folding
  const rooted = focus === undefined ? undefined : areaOfUnit(chart, focus)
  // A line ends on a card, or on the header of the outermost folded unit that hides it; the unit the chart is rooted at is never folded.
  const anchorOf = useCallback(
    (cardKey: string): string => {
      let hidingUnit: string | undefined
      for (let at: string | undefined = chart.areaOfCard.get(cardKey); at !== undefined && at !== ''; at = chart.parentOfArea.get(at)) if (folded.has(at) && at !== rooted?.id) hidingUnit = at
      return hidingUnit === undefined ? `card:${cardKey}` : `head:${hidingUnit}`
    },
    [chart, folded, rooted],
  )
  return (
    <div ref={setRoot} className="pc" role="group" aria-label={label ?? t.org.chartLabel}>
      {rooted === undefined ? (
        <OrgTop answer={answer} areas={chart} labels={labels} reportsTo={reportsTo} folded={folded} onToggle={toggle} />
      ) : (
        <div className="pc-org">
          <UnitArea org={answer.org} focused={focus} area={rooted} chart={chart} labels={labels} reportsTo={reportsTo} folded={folded} onToggle={toggle} />
        </div>
      )}
      <ReportLines root={root} links={chart.links} anchorOf={anchorOf} />
    </div>
  )
}

/** The org chart of people and AI agents: units are areas that nest and fold, the nodes are people and AI agents, and a line means "reports to". */
export function OrgPeopleChart({ chart: answer, fileName, focus }: { chart: OrgChart; fileName: string; focus?: string | undefined }) {
  const { areas, folding } = usePeopleChart(answer)
  return (
    <OrgChartViewer resetKey={`${answer.org}/${focus ?? '' /* stand-in-ok(routing): the key that resets the chart's view when the focus changes */}`} fileName={fileName} extra={<FoldButtons areas={areas} folding={folding} />}>
      <OrgPeopleBody answer={answer} areas={areas} folding={folding} focus={focus} />
    </OrgChartViewer>
  )
}
