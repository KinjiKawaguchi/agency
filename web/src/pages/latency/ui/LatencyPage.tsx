import { keepPreviousData } from '@tanstack/react-query'
import { Navigate } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { ApiError } from '@/api/client'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { metricsQuery } from '@/api/lazyQueries/metrics'
import type { Metrics } from '@/api/metricsApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { setLatencyShown } from '@/shared/lib/trials'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Choice } from '@/shared/ui/choice'
import { Info } from '@/shared/ui/info'
import { kindsOf, tallyOf, type Kind } from '../model/kinds'
import { hoursBetween } from '../model/trend'
import { Goals } from './Goals'
import { KindSection } from './KindSection'
import { VerdictMark } from './VerdictMark'
import './latency.css'
import '@/shared/ui/theme.css'
import '@/i18n/areas/latency'
import '@/i18n/areas/metrics'

const PERIODS = ['1', '7', '30'] as const
type Period = (typeof PERIODS)[number]

const Waiting = () => (
  <Loading>
    <Skeleton kind="line" />
    <Skeleton kind="line" />
    <Skeleton kind="line" />
    <Skeleton kind="line" />
  </Loading>
)

/** What was measured, for the node's owner. It is no setting, so it has a page of its own, which the menu leads to once a developer asked for it in the settings. */
export function LatencyPage() {
  const { t } = useI18n()
  const text = t.latency
  const [period, setPeriod] = useState<Period>('1')
  // The numbers of the period before stay as `partial` while another period is asked: they are not this period's, and lines without numbers stand for them.
  const metrics = useRead({ ...metricsQuery(useApi(), Number(period)), placeholderData: keepPreviousData })
  const failure = metrics.status === 'unreadable' ? errorOf(metrics.failures) : undefined
  // Nothing of the page is drawn before the node has answered: for who may not read it there is no page, and no hint of one.
  if (metrics.status === 'loading') return <Waiting />
  if (failure instanceof ApiError && failure.status === 403) return <NotHere />
  const kinds = metrics.status === 'complete' ? kindsOf(metrics.value) : undefined
  return (
    <div className="latency">
      <h1 className="page-title">
        <Icon name="latency" />
        {t.nav.latency}
      </h1>
      <div className="latency-top">
        <Choice label={text.period} options={PERIODS.map((value) => ({ value, word: text.periods[value] }))} value={period} onChange={setPeriod} />
        {kinds === undefined || kinds.length === 0 ? null : <Overall kinds={kinds} />}
      </div>
      {failure !== undefined ? <Failed failure={failure} /> : metrics.status === 'complete' && kinds !== undefined ? <Report metrics={metrics.value} kinds={kinds} /> : <Waiting />}
    </div>
  )
}

/** The node does not give its measurements to this viewer: the way here goes from the menu, and the settings open. */
function NotHere() {
  useEffect(() => setLatencyShown(false), [])
  return <Navigate to="/settings" replace />
}

/** Whether anything is past its limit, and how the numbers are read. */
function Overall({ kinds }: { kinds: readonly Kind[] }) {
  const { t } = useI18n()
  const text = t.latency
  const { judged, over, undetermined } = tallyOf(kinds)
  return (
    <p>
      {judged === 0 ? null : (
        <span role="status">
          {over > 0 ? <VerdictMark verdict="over" isSaid={false} /> : undetermined > 0 ? <VerdictMark verdict="undetermined" isSaid={false} /> : <Icon name="check" />}
          {over > 0 ? text.overCount(over) : undetermined > 0 ? text.unclearCount(undetermined) : text.allWithin}
        </span>
      )}
      <Info label={text.howToRead}>{text.reading}</Info>
    </p>
  )
}

function Report({ metrics, kinds }: { metrics: Metrics; kinds: readonly Kind[] }) {
  const { t } = useI18n()
  if (kinds.length === 0) return <Nothing word={t.metrics.none} />
  const hours = hoursBetween(metrics.from /* shown-ok(period): the first time of the range of the series */, metrics.until)
  return (
    <>
      {kinds.map((kind) => (
        <KindSection key={kind.id} kind={kind} hours={hours} />
      ))}
      <Goals goals={metrics.objectives} />
    </>
  )
}

/** What a read that failed says: the node does not measure (404, not an alert), could not answer (503), or failed some other way. */
function Failed({ failure }: { failure: Error }) {
  const { t } = useI18n()
  const status = failure instanceof ApiError ? failure.status : undefined
  if (status === 404) return <Nothing word={t.metrics.unavailable} />
  return <Nothing word={status === 503 ? t.metrics.couldNotAnswer : failureText(t, failure)} isTrouble />
}

const Nothing = ({ word, isTrouble = false }: { word: string; isTrouble?: boolean }) => (
  <div className="latency-nothing" role={isTrouble ? 'alert' : undefined}>
    <Icon name="latency" />
    <p>{word}</p>
  </div>
)
