import { keepPreviousData } from '@tanstack/react-query'
import { useState } from 'react'
import { ApiError } from '../api/client'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import type { LatencySeries, Metrics } from '../api/metricsApi'
import { metricsQuery } from '../api/lazyQueries/metrics'
import { useI18n } from '../i18n'
import { errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { Skeleton } from '../shared/Skeleton'
import { BudgetCard } from './BudgetCard'
import { GroupTable } from './GroupTable'
import { Objectives } from './Objectives'
import { TrendCard } from './TrendCard'
import './metrics.css'
import '../i18n/areas/metrics'
import '../theme/flat.css'

export const METRICS_PERIODS = [1, 7, 30] as const

/**
 * The node's own response times, for the owner. `isInRow` is true where a heading and a line already say what the section is (the settings row of it): it keeps only what a time means (at most), beside the numbers.
 * Nothing of the section is drawn until the node has answered for the
 * first time (only a skeleton): a node that says this is not the viewer's to read (403) then leaves nothing behind, with
 * no heading and no hint that there is something; a node that does not measure (404) says so in one line; an answer
 * with no series says nothing was measured, which is not 0 ms. Another period keeps the section and draws a skeleton
 * where the numbers were, since numbers of the first period must not stand under the second one's button.
 */
export function NodeSpeedSection({ isInRow = false }: { isInRow?: boolean }) {
  const { t } = useI18n()
  const api = useApi()
  const [days, setDays] = useState<(typeof METRICS_PERIODS)[number]>(1)
  // The numbers of the period before stay as `partial` while another period is asked: they are not this period's, and the section draws a skeleton for them.
  const metrics = useRead({ ...metricsQuery(api, days), placeholderData: keepPreviousData })
  const failure = metrics.status === 'unreadable' ? errorOf(metrics.failures) : undefined
  // The owner's own section is not there for anyone else: not an error, and nothing to say.
  if (failure instanceof ApiError && failure.status === 403) return null
  if (metrics.status === 'loading') return <Skeleton kind="box" />
  const text = t.metrics
  return (
    <section className="ev-team mt-section" {...(isInRow ? { 'aria-label': text.title } : { 'aria-labelledby': 'mt-title' })}>
      {isInRow ? null : <h2 className="sub-head" id="mt-title">{text.title}</h2>}
      <p className="muted">{isInRow ? text.bounds : `${text.lead} ${text.bounds}`}</p>
      <div className="period" role="group" aria-label={text.period}>
        {METRICS_PERIODS.map((one) => (
          <button key={one} className={`btn small${one === days ? ' primary' : ''}`} type="button" aria-pressed={one === days} onClick={() => setDays(one)}>
            {text.days(one)}
          </button>
        ))}
      </div>
      {failure !== undefined ? <FailedReport failure={failure} /> : metrics.status === 'complete' ? <Report metrics={metrics.value} /> : <Skeleton kind="box" />}
    </section>
  )
}

/** What a read that failed says: the node does not measure (404, not an alert), could not answer (503), or failed some other way. */
function FailedReport({ failure }: { failure: Error }) {
  const { t } = useI18n()
  const status = failure instanceof ApiError ? failure.status : undefined
  return (
    <p className="empty" role={status === 404 ? undefined : 'alert'}>
      {status === 404 ? t.metrics.unavailable : status === 503 ? t.metrics.couldNotAnswer : failureText(t, failure)}
    </p>
  )
}

/** What each client that reports waited for its own calls, apart: the web client and the apps are not one reader, and a network in between is in every figure. */
function ClientTables({ series }: { series: readonly LatencySeries[] }) {
  const { t } = useI18n()
  const text = t.metrics.groups
  const clients = [...new Set(series.filter((one) => one.kind === 'client').map((one) => one.client))].sort((a, b) => clientOrder(a) - clientOrder(b))
  return (
    <>
      {clients.map((client) => (
        <GroupTable key={client ?? 'none'} series={series} client={client} kind="client" title={text.clientTitle(client === 'web' ? text.clients.web : client === 'ios' ? text.clients.ios : text.clients.other)} />
      ))}
    </>
  )
}

const clientOrder = (client: string | undefined): number => (client === 'web' ? 0 : client === 'ios' ? 1 : 2)

function Report({ metrics }: { metrics: Metrics }) {
  const { t } = useI18n()
  if (metrics.series.length === 0) return <p className="empty">{t.metrics.none}</p>
  return (
    <>
      {metrics.budgetInNodeReadP95Ms === undefined ? null : <BudgetCard series={metrics.series} budgetMs={metrics.budgetInNodeReadP95Ms} />}
      <Objectives objectives={metrics.objectives} />
      <GroupTable series={metrics.series} kind="serve" title={t.metrics.groups.title} />
      <GroupTable series={metrics.series} kind="call" title={t.metrics.groups.callsTitle} />
      <ClientTables series={metrics.series} />
      <TrendCard series={metrics.series} from={metrics.from /* shown-ok(period): the first time of the range of the series */} until={metrics.until} budgetMs={metrics.budgetInNodeReadP95Ms} />
    </>
  )
}
