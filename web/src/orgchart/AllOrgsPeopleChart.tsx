import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import type { OrgChart } from '../api/clientApi'
import { useI18n } from '../i18n'
import { OrgChartViewer } from '../org/OrgChartViewer'
import { Waiting } from '../org/OrgNodes'
import type { Mine } from '../org/tree'
import { FoldButtons, OrgPeopleBody, usePeopleChart } from './OrgPeopleChart'
import './orgchart.css'
import '../i18n/areas/org'
import '../i18n/areas/chart'

/** What the node answered of one org's chart: it is being read, it could not be, or it is here. */
export type OrgChartResult = { state: 'loading' } | { state: 'failed' } | { state: 'older' } | { state: 'ready'; chart: OrgChart; mine: Mine }

export interface OrgOfAll {
  id: string
  label: string
  result: OrgChartResult
}

/** The heading of an org's area: its label, and the way to open the chart of that org alone. */
function OrgBar({ org, children }: { org: Pick<OrgOfAll, 'id' | 'label'>; children?: ReactNode }) {
  const { t } = useI18n()
  return (
    <div className="pc-orgbar">
      <h2 className="pc-orgtitle">{org.label}</h2>
      <Link className="pc-orgopen" to="/org" search={{ org: org.id }}>{t.chart.openOrg(org.label)}</Link>
      {children}
    </div>
  )
}

/** One org of the chart of every org, as its own chart is drawn: its folding and its lines are its own. */
function ReadyOrg({ org, chart, mine }: { org: OrgOfAll; chart: OrgChart; mine: Mine }) {
  const { areas, folding } = usePeopleChart(chart)
  return (
    <section className="pc-orgarea" aria-label={org.label}>
      <OrgBar org={org}>
        <Waiting count={mine} />
        <FoldButtons areas={areas} folding={folding} />
      </OrgBar>
      <OrgPeopleBody answer={chart} areas={areas} folding={folding} label={org.label} />
    </section>
  )
}

/** An org of the chart of every org that is not here yet, or cannot be read: said in its place. */
function MissingOrg({ org }: { org: OrgOfAll }) {
  const { t } = useI18n()
  return (
    <section className="pc-orgarea" aria-label={org.label}>
      <OrgBar org={org} />
      {org.result.state === 'loading' ? <p className="pc-missing" aria-busy="true">{t.loading.label}</p> : <p className="pc-missing" role="alert">{t.org.orgUnavailable}</p>}
    </section>
  )
}

/** An org the node does not draw as a chart of people (it is not written in units, or the viewer is not given the chart): drawn as the chart of its departments and teams, in its own area. */
function OlderOrg({ org, children }: { org: OrgOfAll; children: ReactNode }) {
  return (
    <section className="pc-orgarea" aria-label={org.label}>
      <OrgBar org={org} />
      {children}
    </section>
  )
}

/**
 * The chart of every org the account has: one area for each, in the order the node lists them, each drawn as that org's own chart is, one after the
 * other (side by side would be as wide as all of them together, and a phone has one list). An org that is being read or cannot be is a line in its place, and an org that is
 * not in units is drawn as the chart of its departments and teams (`older`), in its own area, so that each org is drawn as its own shape asks.
 */
export function AllOrgsPeopleChart({ orgs, older }: { orgs: readonly OrgOfAll[]; older: (org: OrgOfAll) => ReactNode }) {
  const { t } = useI18n()
  const ready = orgs.filter((org) => org.result.state === 'ready').length
  return (
    <OrgChartViewer resetKey={`all/${ready}`} fileName="org-chart-all-orgs">
      <div className="pc-all" role="group" aria-label={t.org.allChartLabel}>
        {orgs.map((org) => {
          if (org.result.state === 'ready') return <ReadyOrg key={org.id} org={org} chart={org.result.chart} mine={org.result.mine} />
          if (org.result.state === 'older') return <OlderOrg key={org.id} org={org}>{older(org)}</OlderOrg>
          return <MissingOrg key={org.id} org={org} />
        })}
      </div>
    </OrgChartViewer>
  )
}
