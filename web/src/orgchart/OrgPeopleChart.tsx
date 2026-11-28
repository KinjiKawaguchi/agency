import { useCallback, useMemo, useState } from 'react'
import type { OrgChart } from '../api/clientApi'
import { useI18n } from '../i18n'
import { OrgChartViewer } from '../org/OrgChartViewer'
import { buildAreas } from './areas'
import { useFolding } from './foldState'
import { PersonCard } from './PersonCard'
import { ReportLines } from './ReportLines'
import { UnitArea } from './UnitArea'
import './orgchart.css'

/** The org chart of people and AI agents: units are areas that nest and fold, the nodes are people and AI agents, and a line means "reports to". */
export function OrgPeopleChart({ chart: answer, fileName }: { chart: OrgChart; fileName: string }) {
  const { t } = useI18n()
  // The lines are drawn from where the chart's boxes are, so they need the chart itself once it is on the page: a ref would not say so.
  const [root, setRoot] = useState<HTMLDivElement | null>(null)
  const chart = useMemo(() => buildAreas(answer), [answer])
  const labels = useMemo(() => new Map(answer.members.map((member) => [member.id, member.label])), [answer])
  const reportsTo = useMemo(() => new Map(answer.members.flatMap((member) => (member.reportsTo === undefined ? [] : [[member.id, labels.get(member.reportsTo) ?? member.reportsTo] as const]))), [answer, labels])
  const { folded, toggle, foldAll, unfoldAll } = useFolding(answer.org, chart.foldable)
  // A line ends on a card, or on the header of the outermost folded unit that hides it.
  const anchorOf = useCallback(
    (cardKey: string): string => {
      let hidingUnit: string | undefined
      for (let at: string | undefined = chart.areaOfCard.get(cardKey); at !== undefined && at !== ''; at = chart.parentOfArea.get(at)) if (folded.has(at)) hidingUnit = at
      return hidingUnit === undefined ? `card:${cardKey}` : `head:${hidingUnit}`
    },
    [chart, folded],
  )
  const isEmpty = chart.root.cards.length === 0 && chart.root.children.length === 0
  const folding = (
    <div className="pc-fold" role="group" aria-label={t.chart.folding}>
      <button type="button" className="btn small" disabled={chart.foldable.every((id) => folded.has(id))} onClick={foldAll}>{t.chart.foldAll}</button>
      <button type="button" className="btn small" disabled={folded.size === 0} onClick={unfoldAll}>{t.chart.unfoldAll}</button>
    </div>
  )
  return (
    <OrgChartViewer resetKey={answer.org} fileName={fileName} extra={folding}>
      <div ref={setRoot} className="pc" role="group" aria-label={t.org.chartLabel}>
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
                    <PersonCard key={card.key} card={card} reportsTo={reportsTo.get(card.member.id)} />
                  ))}
                </ul>
              )}
              <div className="pc-areas">
                {chart.root.children.map((area) => (
                  <UnitArea key={area.id} area={area} chart={chart} labels={labels} reportsTo={reportsTo} folded={folded} onToggle={toggle} />
                ))}
              </div>
            </div>
          )}
        </div>
        <ReportLines root={root} links={chart.links} anchorOf={anchorOf} />
      </div>
    </OrgChartViewer>
  )
}
