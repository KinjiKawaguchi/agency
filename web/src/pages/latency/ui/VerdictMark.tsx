import { useI18n } from '@/i18n'
import type { Verdict } from '../model/latency'
import '@/i18n/areas/latency'

/** Marks a time that is past its limit, or that nobody can tell of; one within it has no mark. */
export function VerdictMark({ verdict, calls, isSaid = true }: { verdict: Verdict['kind'] | undefined; /** How many calls of a group it is told of, where it is not of the group itself. */ calls?: number | undefined; /** Off where the words beside it say the same. */ isSaid?: boolean }) {
  const { t } = useI18n()
  if (verdict === undefined || verdict === 'within') return null
  const isOver = verdict === 'over'
  const text = t.latency
  const word = calls === undefined ? (isOver ? text.isOver : text.isUnclear) : isOver ? text.callsOver(calls) : text.callsUnclear(calls)
  return (
    <i className="latency-mark" data-over={isOver || undefined} {...(isSaid ? { role: 'img', 'aria-label': word, title: word } : { 'aria-hidden': true })}>
      {isOver ? '!' : '?'}
    </i>
  )
}
