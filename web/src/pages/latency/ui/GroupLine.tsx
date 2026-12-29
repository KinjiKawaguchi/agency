import { Fragment, lazy, Suspense, useState, type ComponentProps, type ComponentType } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Fold } from '@/shared/ui/fold'
import { askAgain } from '@/shared/lib/loading'
import { groupName } from '../model/groupName'
import type { KindGroup } from '../model/kinds'
import { verdictOf, type Bound } from '../model/latency'
import { hasHours, trendFor } from '../model/trend'
import { lengthOf, useTimes } from './useTimes'
import type { HourTrend as Trend } from './HourTrend'
import { VerdictMark } from './VerdictMark'
import '@/i18n/areas/latency'
import '@/i18n/areas/metrics'

/** Fetched when a group is first opened. One that cannot be fetched is left out: the numbers and the calls beside it are all there. */
const HourTrend = lazy<ComponentType<ComponentProps<typeof Trend>>>(() => askAgain(() => import('./HourTrend')).then((one) => ({ default: one.HourTrend }), () => ({ default: () => null })))

/** A 95% as a bar against its limit: what is past the limit is red. The number beside it says the same. */
function Bar({ value, limitMs, isOver, most }: { value: number; limitMs: number | undefined; isOver: boolean; most: number }) {
  const part = (one: number): string => `${(one / most) * 100}%`
  const own = limitMs === undefined || !isOver ? value : limitMs
  return (
    <span className="latency-bar" aria-hidden="true">
      <span style={{ width: part(own) }} data-whole={own === value || undefined} />
      {limitMs === undefined ? null : (
        <>
          {isOver ? <span data-over style={{ left: part(limitMs), width: part(value - limitMs) }} /> : null}
          <i style={{ left: part(limitMs) }} />
        </>
      )}
    </span>
  )
}

interface GroupLineProps {
  group: KindGroup
  limitMs: number | undefined
  /** The longest time of the kind: its bars share one scale. */
  most: number
  /** The hours the node gives; none for a period it gives only as a whole. */
  hours: readonly number[]
}

/** One group: its 95% against the limit, and, opened, its hours and each of its calls. */
export function GroupLine({ group, limitMs, most, hours }: GroupLineProps) {
  const { t, fmt } = useI18n()
  const text = t.latency
  const { time } = useTimes()
  const [isOpen, setOpen] = useState(false)
  // What is inside is drawn once it was asked for, and stays, so that it can fold away.
  const [wasOpened, setWasOpened] = useState(false)
  const name = groupName(t.metrics.groups.names, group.key)
  const said = (value: Bound | undefined): string => (value === undefined ? '' : time(value))
  const more = [
    [text.median, said(group.p50)],
    ['99%', said(group.p99)],
    [text.count, fmt.integer(group.count)],
    [text.errors, fmt.integer(group.errors)],
  ] as const
  const toggle = (): void => {
    setWasOpened(true)
    setOpen(!isOpen)
  }
  return (
    <li>
      <button type="button" className="latency-row" aria-expanded={isOpen} onClick={toggle}>
        <span className="latency-name">
          <span>{name}</span> <VerdictMark verdict={group.mark?.verdict} calls={group.mark?.calls} />
        </span>{' '}
        {group.p95 === undefined ? <span /> : <Bar value={lengthOf(group.p95)} limitMs={limitMs} isOver={group.verdict === 'over'} most={most} />}
        <span className="latency-main">
          <span className="sr-only">95%</span> {said(group.p95)}
        </span>{' '}
        {more.map(([word, value]) => (
          <Fragment key={word}>
            <span className="latency-more">
              <span className="sr-only">{word}</span> {value}
            </span>{' '}
          </Fragment>
        ))}
        <span className="latency-chevron">
          <Icon name="back" />
        </span>
      </button>
      <Fold isOpen={isOpen}>{wasOpened ? <Detail name={name} group={group} limitMs={limitMs} hours={hours} more={more} /> : null}</Fold>
    </li>
  )
}

function Detail({ name, group, limitMs, hours, more }: Pick<GroupLineProps, 'group' | 'limitMs' | 'hours'> & { name: string; more: readonly (readonly [string, string])[] }) {
  const { t, fmt } = useI18n()
  const text = t.latency
  const { time } = useTimes()
  const { points, isExact } = trendFor(group.series, hours)
  return (
    <div className="latency-detail">
      <dl>
        {more.map(([word, value]) => (
          <div key={word}>
            <dt>{word}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      {hours.length === 0 ? (
        <p className="latency-quiet">
          <Icon name="clock" />
          {text.onlyShort}
        </p>
      ) : hasHours(points) ? (
        <Suspense fallback={<div className="latency-coming" />}>
          <HourTrend key={hours.length} name={name} points={points} limitMs={limitMs} isExact={isExact} />
        </Suspense>
      ) : null}
      <ul className="latency-routes" aria-label={text.routes(name)}>
        {group.routes.map((route) => (
          <li key={route.key}>
            <code title={route.key}>{route.key}</code>
            {route.errors === 0 ? null : (
              <small>
                {text.errors} {fmt.integer(route.errors)}
              </small>
            )}
            <VerdictMark verdict={limitMs === undefined ? undefined : verdictOf(route.p95, limitMs)?.kind} />
            {route.p95 === undefined ? null : <span>{time(route.p95)}</span>}
          </li>
        ))}
      </ul>
    </div>
  )
}
