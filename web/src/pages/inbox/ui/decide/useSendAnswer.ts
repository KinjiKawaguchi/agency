import { useCallback } from 'react'
import { requestKey } from '@/api/teams'
import { writeFailureText } from '@/api/writeFailure'
import { CannotSignError, useSignDecision } from '@/device/useDecide'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import type { Messages } from '@/i18n/en'
import type { KeptDecision } from '@/outbox/entry'
import { useOutbox } from '@/outbox/OutboxProvider'
import { asGiven } from '@/shared/printable'
import { sentTextOf } from '../../model/placedComment'

/** The option the draft picked, with its label as the node gave it (what is sent back is never the shown form). */
function chosenOf(item: DeskItem, draft: Draft): { choice?: string; choiceLabel?: string } {
  if (draft.choice === null) return {}
  const option = item.request.options.find((one) => one.key === draft.choice)
  // Stryker disable next-line ConditionalExpression: a draft holds a key of the request's own options (the box offers no other), so the option is always found
  const label = option === undefined ? undefined : asGiven(option, 'text')
  // Stryker disable next-line ConditionalExpression: an `undefined` label and an absent one are the same to what signs it
  return { choice: draft.choice, ...(label === undefined ? {} : { choiceLabel: label }) }
}

/** Why an answer was not signed or not kept to be sent. */
export function sendFailureText(t: Messages, failure: unknown): string {
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.desk.paper.cannotSign.unsupported : t.desk.paper.cannotSign.prompt
  return writeFailureText(t, t.desk.paper.sendFailed, failure)
}

/**
 * Signs an answer to a request on this device and hands it to the outbox, which sends it in the background: the request leaves the pile at once. `kept` is the whole draft, which comes back if the
 * answer is given up before the node took it. It fails, and nothing is sent, where this device does not sign it.
 */
export function useSendAnswer(): (item: DeskItem, draft: Draft, kept: Draft) => Promise<KeptDecision> {
  const sign = useSignDecision()
  const outbox = useOutbox()
  return useCallback(
    async (item, draft, kept) => {
      const chosen = chosenOf(item, draft)
      const signed = await sign({ org: item.view.org, team: item.view.team, answerWith: item.request.answerWith, title: asGiven(item.request, 'title') ?? item.request.title, text: sentTextOf(draft), ...chosen })
      // Stryker disable next-line ConditionalExpression,OptionalChaining: a key that is not an option's finds none, as an absent key does, and a chosen key is always an option's
      const chosenLabel = chosen.choice === undefined ? undefined : item.request.options.find((one) => one.key === chosen.choice)?.text
      const decision: KeptDecision = {
        kind: 'answer',
        id: signed.envelope.body.id,
        org: item.view.org,
        team: item.view.team,
        itemKey: requestKey(item.view, item.request),
        itemTitle: item.request.title,
        // Stryker disable next-line ConditionalExpression: a key with no value and no key read the same, as the entry is kept as JSON
        ...(chosenLabel === undefined ? {} : { chosenLabel }),
        text: sentTextOf(draft),
        draft: kept,
        envelope: signed.envelope,
        title: signed.title,
        // Stryker disable next-line ConditionalExpression: a key with no value and no key read the same, as the entry is kept as JSON
        ...(signed.choiceLabel === undefined ? {} : { choiceLabel: signed.choiceLabel }),
        createdAt: new Date().toISOString(),
        attempts: 0,
        phase: 'sending',
      }
      outbox.enqueue(decision)
      return decision
    },
    [outbox, sign],
  )
}
