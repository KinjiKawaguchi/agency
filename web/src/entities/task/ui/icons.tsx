import type { ShownPriority, ShownStatus } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { priorityWord } from '../model/priorityWord'
import { levelOf } from '../model/items'
import '@/i18n/areas/unitTasks'
import './stateIcon.css'

/**
 * A priority as an icon: "!" for the highest, three bars with 3, 2 or 1 of them dark for high, medium and low, and three light bars for deferred and none.
 * Drawn from the priority the node gave; named by the same words for a screen reader and as the hover text, so that nobody has to guess what the bars mean.
 */
export function PriorityIcon({ priority, isFromParent = false }: { priority: ShownPriority | undefined; isFromParent?: boolean }) {
  const { t } = useI18n()
  const level = levelOf(priority)
  const own = t.unitTasks.priorityOf(t.unitTasks.priorities[priorityWord(priority)])
  const label = isFromParent ? t.unitTasks.fromParent(own) : own
  if (level >= 4) {
    return (
      <svg className="ut-icon ut-priority" role="img" aria-label={label} viewBox="0 0 16 16" width="16" height="16">
        <title>{label}</title>
        <rect x="1.5" y="1.5" width="13" height="13" rx="2" fill="currentColor" />
        <path d="M8 4.2v5" stroke="var(--bg)" strokeWidth="1.8" strokeLinecap="round" />
        <circle cx="8" cy="11.7" r="1" fill="var(--bg)" />
      </svg>
    )
  }
  return (
    <svg className="ut-icon ut-priority" role="img" aria-label={label} viewBox="0 0 16 16" width="16" height="16">
      <title>{label}</title>
      {[0, 1, 2].map((bar) => (
        <rect key={bar} x={2 + bar * 4.5} y={10 - bar * 3.5} width="3" height={4 + bar * 3.5} rx="0.6" fill="currentColor" opacity={bar < Math.max(0, level) ? 1 : 0.25} />
      ))}
    </svg>
  )
}

/** A task's state as an icon (decorative where the word is written beside it): a dashed circle for the backlog, an empty one for next, a half one for work in progress, an arrow for release and a check for done. */
export function StateIcon({ state, decorative = false }: { state: ShownStatus; decorative?: boolean }) {
  const { t } = useI18n()
  const label = t.unitTasks.states[state]
  const named = decorative ? ({ 'aria-hidden': true } as const) : ({ role: 'img', 'aria-label': label } as const)
  const common = { className: `ut-icon ut-state ut-state-${state}`, ...named, viewBox: '0 0 16 16', width: 16, height: 16, fill: 'none', stroke: 'currentColor', strokeWidth: 1.5 } as const
  switch (state) {
    case 'backlog':
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="6" strokeDasharray="2.2 2.2" />
        </svg>
      )
    case 'next':
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="6" />
        </svg>
      )
    case 'inProgress':
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="6" />
          <path d="M8 2a6 6 0 0 1 0 12z" fill="currentColor" stroke="none" />
        </svg>
      )
    case 'release':
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="6" />
          <path d="M8 11V5.5M5.5 8 8 5.5 10.5 8" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      )
    case 'done':
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="6" fill="currentColor" />
          <path d="m5.3 8.2 1.8 1.8 3.6-3.8" stroke="var(--bg)" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      )
    default:
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="6" />
          <path d="M6.4 6.3a1.7 1.7 0 1 1 2.4 1.5c-.5.3-.8.6-.8 1.2M8 11.4v.1" strokeLinecap="round" />
        </svg>
      )
  }
}
