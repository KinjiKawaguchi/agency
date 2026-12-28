import type { PriorityChoice } from '@/api/clientApi'
import type { ShownTicket } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { NativeSelect, NativeSelectOption } from '@/shared/ui/native-select'
import { sourceOf } from './order'
import { usePrioritySender } from './usePrioritySender'
import { PriorityIcon } from './icons'
import { priorityWord } from './priorityWord'
import '@/i18n/areas/unitTasks'

/** The five priorities the owner picks from in the detail; clearing the task's own value is offered beside them when it has one. */
const PICKS = ['highest', 'high', 'medium', 'low', 'deferred'] as const

/** Work whose effective priority is deferred or none is not handed out (docs/glossary.md, "Priority"); a priority the page does not know says nothing. */
const isHandedOut = (ticket: ShownTicket): boolean => ticket.effectivePriority !== undefined && ticket.effectivePriority !== 'deferred'

/**
 * The priority of a task in its detail: a choice of five where the owner can change it (the board gave the task a target for it and the node takes priorities), shown
 * as it is now; the pick is the decision the tasks screen sends, signed by this device and kept like any decision. Where it cannot be changed it is an icon and a word with
 * a small sentence that says so. When the task has no value of its own, what counts is its project's, and the row says so. A value of its own can be cleared: a task in
 * a project then takes the project's, and a project or a task in no project has none. Work that is not handed out says so.
 */
export function PriorityRow({ org, team, ticket, isInProject }: { org: string; team: string; ticket: ShownTicket; isInProject: boolean }) {
  const { t } = useI18n()
  const text = t.unitTasks
  const { isAvailable, isKnown, isSigning, choose } = usePrioritySender({ org, team }, ticket)
  const word = text.priorities[priorityWord(ticket.effectivePriority)]
  const current = priorityWord(ticket.effectivePriority)
  const canClear = sourceOf(ticket) === 'own'
  return (
    <>
      {isAvailable ? (
        <NativeSelect size="sm" aria-label={text.detail.priority} value={current === 'none' ? '' : current} disabled={isSigning} onChange={(event) => void choose(event.target.value as PriorityChoice, text.priorities[event.target.value as PriorityChoice])}>
          {current === 'none' ? (
            <NativeSelectOption value="" disabled>
              {text.priorities.none}
            </NativeSelectOption>
          ) : null}
          {PICKS.map((pick) => (
            <NativeSelectOption key={pick} value={pick}>
              {text.priorities[pick]}
            </NativeSelectOption>
          ))}
          {canClear ? <NativeSelectOption value="none">{isInProject ? text.detail.clearToProject : text.detail.clear}</NativeSelectOption> : null}
        </NativeSelect>
      ) : (
        <>
          <PriorityIcon priority={ticket.effectivePriority} /> {word}
          {isKnown ? <span className="muted ut-note">{text.detail.cannotChange}</span> : null}
        </>
      )}
      {sourceOf(ticket) === 'epic' ? <span className="muted ut-note">{text.detail.effectiveFromProject(word)}</span> : null}
      {isHandedOut(ticket) ? null : <span className="muted ut-note">{text.detail.notHandedOut}</span>}
    </>
  )
}
