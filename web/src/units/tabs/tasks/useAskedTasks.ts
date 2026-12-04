import { useMemo } from 'react'
import { useApi } from '../../../api/context'
import { decisionsQuery } from '../../../api/queries'
import { useOutbox } from '../../../outbox/OutboxProvider'
import { completeOf } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'

/** A task the owner asked for that the node's tickets answer does not hold yet. */
export interface AskedTask {
  /** The decision's own id (the envelope's), which the outbox and the node's log both name it by. */
  id: string
  org: string
  team: string
  /** Where the task was asked for (the node's `createWith`), which says the project. */
  place: string
  title: string
  choice: string | undefined
}

/**
 * The tasks the owner asked for and the tickets answer does not hold yet: those this browser keeps and is still sending (not one the node refused: that is told where
 * decisions are, with the way to send it again or to discard it, and the node will not make it), and those the node took and has queued for the team's node (the decision log says
 * `queued`), which stay until the log says they are no more queued. A task is named once, by the decision's id, whichever of the two says it.
 */
export function useAskedTasks(org: string): readonly AskedTask[] {
  const api = useApi()
  const kept = useOutbox().entries
  const log = completeOf(useRead(decisionsQuery(api)))
  return useMemo(() => {
    const sending = kept.flatMap((entry): AskedTask[] =>
      entry.kind === 'ticket' && entry.phase !== 'failed' && entry.org === org ? [{ id: entry.id, org: entry.org, team: entry.team, place: entry.envelope.body.target, title: entry.itemTitle, choice: entry.draft.choice ?? undefined }] : [],
    )
    // Before the log has been read nothing is known to be queued at the node: only what this browser keeps is drawn.
    // Stryker disable next-line ArrayDeclaration: a stand-in entry has no kind, so it makes no task whatever it holds
    const queued = (log?.entries ?? []) /* stand-in-ok(optional): the log not read yet says no decision is queued */
      .flatMap((entry): AskedTask[] =>
        entry.kind === 'createTicket' && entry.state.kind === 'queued' && entry.org === org && !sending.some((one) => one.id === entry.id)
          ? [{ id: entry.id, org: entry.org, team: entry.team, place: entry.target, title: entry.title ?? entry.text, choice: entry.choice }]
          : [],
      )
    return [...sending, ...queued]
  }, [kept, log, org])
}
