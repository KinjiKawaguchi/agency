import '@/i18n/areas/oneByOne'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { AlertMark } from '@/shared/ui/alert-mark'
import type { RunResult } from './useRun'

const TALLY = [
  { is: 'decided', icon: 'check' },
  { is: 'putOff', icon: 'clock' },
  { is: 'inTalk', icon: 'chat' },
  { is: 'waiting', icon: 'clock' },
  { is: 'failed', icon: null },
] as const

/** Nothing waits any more: how many of each were done, and how many can go on. */
export function Summary({ results: all }: { results: readonly RunResult[] }) {
  const { t } = useI18n()
  const text = t.oneByOne
  const freed = all.reduce((sum, one) => sum + one.freed, 0)
  return (
    <div className="run-end" role="status">
      <svg viewBox="0 0 48 48" aria-hidden="true" focusable="false">
        <circle cx="24" cy="24" r="20" />
        <path d="m15.5 24.5 6 6L33 18" />
      </svg>
      <h2>{text.handled(all.length)}</h2>
      {freed === 0 ? null : <p>{text.goesOn(freed)}</p>}
      <ul>
        {TALLY.map(({ is, icon }) => ({ is, icon, count: all.filter((one) => one.is === is).length }))
          .filter(({ count }) => count > 0)
          .map(({ is, icon, count }) => (
            <li key={is}>
              {icon === null ? <AlertMark /> : <Icon name={icon} />}
              <b>{text.count(count)}</b>
              {text.tally[is]}
            </li>
          ))}
      </ul>
    </div>
  )
}
