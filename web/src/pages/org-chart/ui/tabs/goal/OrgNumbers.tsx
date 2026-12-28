import { useSuspenseQuery } from '@tanstack/react-query'
import { useApi } from '@/api/context'
import { outcomesQuery } from '@/api/lazyQueries/outcomes'
import { useI18n } from '@/i18n'
import { Nothing, Part } from '@/shared/Part'
import { Region } from '@/shared/Region'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { KpiNow } from './KpiNow'
import { KpiTrend } from './KpiTrend'
import '@/i18n/areas/unitResults'
import './goal.css'

interface Props {
  org: string
  /** The KPIs that have a card of their own above, with their numbers on it. */
  drawnAbove: ReadonlySet<string>
}

/**
 * The org's KPIs that the unit has no target for, with their numbers. The Client API provides org-wide KPIs; a unit does not assign or filter them.
 * Whether the viewer has them is not decided here (`useResultsAccess`): this is drawn only for one who has.
 */
export function OrgNumbers({ org, drawnAbove }: Props) {
  const { t } = useI18n()
  return (
    <Region key={org} what={t.unitResults.title} skeleton={<OrgNumbersLoading />}>
      <OrgNumbersRead org={org} drawnAbove={drawnAbove} />
    </Region>
  )
}

function OrgNumbersRead({ org, drawnAbove }: Props) {
  const api = useApi()
  const { t } = useI18n()
  const { data, error, isFetching } = useSuspenseQuery(outcomesQuery(api, org, 90))
  if (error !== null && !isFetching) throw error
  if (data.series.length === 0) return (
    <Part title={t.unitResults.title} icon="results">
      <Nothing icon="results"><strong>{t.unitResults.empty.title}</strong><br />{t.unitResults.empty.text}</Nothing>
    </Part>
  )
  const others = data.series.filter((one) => !drawnAbove.has(one.kpi.id))
  if (others.length === 0) return null
  return (
    <Part title={t.unitResults.title} icon="results">
      {drawnAbove.size > 0 ? null : <p className="muted unit-goal-scope">{t.unitResults.scope}</p>}
      <div className="unit-goal-list">
        {others.map((series) => (
          <article key={series.kpi.id} className="unit-goal-kpi" aria-label={series.kpi.label}>
            <div className="unit-goal-head"><h4>{series.kpi.label}</h4></div>
            <div className="unit-goal-now"><KpiNow series={series} /></div>
            {series.points.length === 0 ? null : <div className="unit-goal-trend"><KpiTrend series={series} until={data.until} days={data.days} /></div>}
          </article>
        ))}
      </div>
    </Part>
  )
}

function OrgNumbersLoading() {
  const { t } = useI18n()
  return (
    <Part title={t.unitResults.title} icon="results">
      <p className="muted unit-goal-scope">{t.unitResults.scope}</p>
      <Loading><div className="unit-goal-kpi"><Skeleton kind="short" /><Skeleton kind="title" /><Skeleton kind="box" /></div></Loading>
    </Part>
  )
}
