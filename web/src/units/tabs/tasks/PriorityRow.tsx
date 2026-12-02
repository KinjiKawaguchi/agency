import type { PriorityChoice } from '../../../api/clientApi'
import type { ShownTicket } from '../../../api/ticketsAnswers'
import { useI18n } from '../../../i18n'
import { sourceOf } from '../../../tickets/order'
import { usePrioritySender } from '../../../tickets/usePrioritySender'
import { PriorityIcon, priorityWord } from './icons'
import '../../../i18n/areas/unitTasks'

/** The five priorities the owner picks from in the detail; `none` is not offered. */
const PICKS = ['highest', 'high', 'medium', 'low', 'deferred'] as const

/**
 * The priority of a task in its detail: a choice of five where the owner can change it (the board gave the task a target for it and the node takes priorities), shown
 * as it is now; the pick is the decision the tasks screen sends, signed by this device and kept like any decision. Where it cannot be changed it is an icon and a word with
 * a small sentence that says so. When the task has no value of its own, what counts is its project's, and the row says so.
 */
export function PriorityRow({ org, team, ticket }: { org: string; team: string; ticket: ShownTicket }) {
  const { t } = useI18n()
  const text = t.unitTasks
  const { isAvailable, isKnown, isSigning, choose } = usePrioritySender({ org, team }, ticket)
  const word = text.priorities[priorityWord(ticket.effectivePriority)]
  const current = priorityWord(ticket.effectivePriority)
  return (
    <>
      {isAvailable ? (
        <select aria-label={text.detail.priority} value={current === 'none' ? '' : current} disabled={isSigning} onChange={(event) => void choose(event.target.value as PriorityChoice, text.priorities[event.target.value as (typeof PICKS)[number]])}>
          {current === 'none' ? (
            <option value="" disabled>
              {text.priorities.none}
            </option>
          ) : null}
          {PICKS.map((pick) => (
            <option key={pick} value={pick}>
              {text.priorities[pick]}
            </option>
          ))}
        </select>
      ) : (
        <>
          <PriorityIcon priority={ticket.effectivePriority} /> {word}
          {isKnown ? <span className="muted ut-note">{text.detail.cannotChange}</span> : null}
        </>
      )}
      {sourceOf(ticket) === 'epic' ? <span className="muted ut-note">{text.detail.effectiveFromProject(word)}</span> : null}
    </>
  )
}
