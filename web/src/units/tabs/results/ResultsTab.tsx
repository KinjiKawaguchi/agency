import { useQuery, useSuspenseQuery } from '@tanstack/react-query'
import { useApi } from '../../../api/context'
import { outcomesQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { isNotTheOwner } from '../../../outcomes/useOutcomesAccess'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { ResultsKpi } from './ResultsKpi'
import '../../../i18n/areas/unitResults'
import '../../../theme/flat.css'
import './results.css'

/** The Client API provides org-wide KPIs; a unit does not assign or filter them. */
export default function ResultsTab({ org }: { org: string }) {
  const api = useApi()
  const { t } = useI18n()
  const read = useQuery(outcomesQuery(api, org, 90))
  // Keep access refusal outside Region, including a refusal returned by its retry.
  if (isNotTheOwner(read.error)) return null
  if (read.isPending) return <section className="unit-results"><ResultsLoading /></section>
  return (
    <section className="unit-results">
      <Region key={org} what={t.unitResults.title} skeleton={<ResultsLoading />}>
        <ResultsRead org={org} />
      </Region>
    </section>
  )
}

function ResultsRead({ org }: { org: string }) {
  const api = useApi()
  const { t } = useI18n()
  const { data, error, isFetching } = useSuspenseQuery(outcomesQuery(api, org, 90))
  if (error !== null && !isFetching) throw error
  if (data.series.length === 0) return (
    <div className="empty unit-results-empty">
      <div className="unit-results-empty-icon"><svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" aria-hidden="true"><path d="M4 4v16h16M7 15l4-5 4 3 5-7" /></svg></div>
      <h4>{t.unitResults.empty.title}</h4>
      <p className="muted">{t.unitResults.empty.text}</p>
    </div>
  )
  return <><ResultsHeading /><div className="unit-results-list">{data.series.map((series) => <ResultsKpi key={series.kpi.id} series={series} until={data.until} days={data.days} />)}</div></>
}

function ResultsHeading() {
  const { t } = useI18n()
  return <><h3>{t.unitResults.title}</h3><p className="muted unit-results-scope">{t.unitResults.scope}</p></>
}

function ResultsLoading() {
  return <><ResultsHeading /><Loading><div className="unit-results-loading unit-results-kpi"><Skeleton kind="short" /><Skeleton kind="title" /><Skeleton kind="box" /></div></Loading></>
}
