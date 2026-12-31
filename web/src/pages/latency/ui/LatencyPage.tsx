import { keepPreviousData, useQueryClient } from '@tanstack/react-query'
import { Navigate } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { metricsQuery } from '@/api/lazyQueries/metrics'
import type { Metrics } from '@/api/metricsApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { readAgain } from '@/reading/readAgain'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { OnDemandPart } from '@/shared/lib/loading'
import { setLatencyShown } from '@/shared/lib/trials'
import { Choice } from '@/shared/ui/choice'
import { Info } from '@/shared/ui/info'
import { ReadFailed } from '@/shared/ui/read-failed'
import { WaitingRows } from '@/shared/ui/waiting-rows'
import { kindsOf, tallyOf, type Kind } from '../model/kinds'
import { hoursBetween } from '../model/hoursBetween'
import { goalsPart } from './goalsPart'
import { groupId, KindSection } from './KindSection'
import { VerdictMark } from './VerdictMark'
import './latency.css'
import '@/shared/ui/theme.css'
import '@/i18n/areas/latency'

const PERIODS = ['1', '7', '30'] as const
type Period = (typeof PERIODS)[number]

const Waiting = () => <WaitingRows count={4} />

/** What was measured, for the node's owner. It is no setting, so it has a page of its own, which the menu leads to once a developer asked for it in the settings. */
export function LatencyPage() {
  const { t } = useI18n()
  const text = t.latency
  const [period, setPeriod] = useState<Period>('1')
  // The groups that are open, kept from one period to the next; until one is pressed it is the first of the page.
  const [opened, setOpened] = useState<readonly string[]>()
  const [isAskedAgain, setAskedAgain] = useState(false)
  const [hasRead, setHasRead] = useState(false)
  const queries = useQueryClient()
  const askAgain = (): void => {
    setAskedAgain(true)
    void readAgain(queries, ['metrics'])
  }
  // The numbers of the period before stay as `partial` while another period is asked: they are not this period's, and lines without numbers stand for them.
  const metrics = useRead({ ...metricsQuery(useApi(), Number(period)), placeholderData: keepPreviousData })
  if (metrics.status === 'complete' && !hasRead) setHasRead(true)
  const failure = metrics.status === 'unreadable' ? errorOf(metrics.failures) : undefined
  // Nothing of the page is drawn before the node has answered: for who may not read it there is no page, and no hint of one.
  if (metrics.status === 'loading' && !isAskedAgain && !hasRead) return <Waiting />
  if (failure instanceof ApiError && failure.status === 403) return <NotHere />
  const kinds = metrics.status === 'complete' ? kindsOf(metrics.value) : undefined
  const canChoosePeriod = hasRead || metrics.status === 'complete'
  return (
    <div className="latency">
      <h1 className="page-title">
        <Icon name="latency" />
        {t.nav.latency}
      </h1>
      {canChoosePeriod ? (
        <div className="latency-top">
          <Choice label={text.period} options={PERIODS.map((value) => ({ value, word: text.periods[value] }))} value={period} onChange={setPeriod} />
          {kinds === undefined || kinds.length === 0 ? null : <Overall kinds={kinds} />}
        </div>
      ) : null}
      {failure !== undefined ? <Failed failure={failure} onRetry={askAgain} /> : metrics.status === 'complete' && kinds !== undefined ? <Report metrics={metrics.value} kinds={kinds} opened={opened} onOpen={setOpened} /> : <Waiting />}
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

interface ReportProps {
  metrics: Metrics
  kinds: readonly Kind[]
  opened: readonly string[] | undefined
  onOpen: (opened: readonly string[]) => void
}

function Report({ metrics, kinds, opened, onOpen }: ReportProps) {
  const { t } = useI18n()
  const [first] = kinds
  if (first === undefined) return <Nothing word={t.latency.nothingYet} />
  const open = opened ?? first.groups.slice(0, 1).map((group) => groupId(first, group))
  const toggle = (id: string): void => onOpen(open.includes(id) ? open.filter((one) => one !== id) : [...open, id])
  const hours = hoursBetween(metrics.from /* shown-ok(period): the first time of the range of the series */, metrics.until)
  return (
    <>
      {kinds.map((kind) => (
        <KindSection key={kind.id} kind={kind} hours={hours} open={open} onToggle={toggle} />
      ))}
      {metrics.objectives.length === 0 ? null : (
        <OnDemandPart source={goalsPart} shape={<WaitingRows count={metrics.objectives.length} />}>
          {(Goals) => <Goals goals={metrics.objectives} />}
        </OnDemandPart>
      )}
    </>
  )
}

/** A read that failed: a node that does not measure (404) is no failure, and has nothing to read again. */
function Failed({ failure, onRetry }: { failure: Error; onRetry: () => void }) {
  const { t } = useI18n()
  if (failure instanceof ApiError && failure.status === 404) return <Nothing word={t.latency.notMeasured} />
  return <ReadFailed error={failure} onRetry={onRetry} refused={t.latency.readRefused} />
}

const Nothing = ({ word }: { word: string }) => (
  <div className="latency-nothing">
    <Icon name="latency" />
    <p>{word}</p>
  </div>
)
