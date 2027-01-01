import { useSuspenseQuery } from '@tanstack/react-query'
import { useApi } from '@/api/context'
import { outcomesQuery } from '@/api/lazyQueries/outcomes'
import { POLL_MS } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Nothing, Part } from '@/shared/Part'
import { Region } from '@/shared/Region'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import { KeptNote } from './KeptNote'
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
  // A read that fails with nothing read throws here, and the region says it. Numbers that were read stay, and are asked for again by themselves as the region would.
  const { data, error, dataUpdatedAt, isFetching, refetch } = useSuspenseQuery({ ...outcomesQuery(api, org, 90), refetchInterval: (query) => (query.state.status === 'error' ? POLL_MS : false) })
  const kept = error === null ? null : (
    <div className="region-failed">
      <KeptNote from={dataUpdatedAt} />
      <PlainButton look="outline" aria-busy={isFetching} onClick={() => void refetch({ cancelRefetch: false })}>{t.loading.tryAgain}</PlainButton>
    </div>
  )
  if (data.series.length === 0) return (
    <Part title={t.unitResults.title} icon="results">
      {kept}
      <Nothing icon="results"><strong>{t.unitResults.empty.title}</strong><br />{t.unitResults.empty.text}</Nothing>
    </Part>
  )
  const others = data.series.filter((one) => !drawnAbove.has(one.kpi.id))
  if (others.length === 0) return null
  return (
    <Part title={t.unitResults.title} icon="results">
      {kept}
      {drawnAbove.size > 0 ? null : <p className="muted unit-goal-scope">{t.unitResults.scope}</p>}
      <div className="unit-goal-list">
        {others.map((series) => (
          <article key={series.kpi.id} className="unit-goal-kpi" aria-label={series.kpi.label}>
            <div className="unit-goal-head"><h4>{series.kpi.label}</h4></div>
            <div className="unit-goal-now"><KpiNow series={series} /></div>
            {series.points.length === 0 ? null : <div className="unit-goal-trend"><KpiTrend series={series} /></div>}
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
