import { useCallback } from 'react'
import { requestKey } from '@/api/teams'
import { writeFailureText } from '@/api/writeFailure'
import { CannotSignError } from '@/entities/device-key'
import { useSignDecision } from '@/features/sign-decision'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import type { Messages } from '@/i18n/en'
import { useOutbox, type KeptDecision } from '@/entities/outbox'
import { asGiven } from '@/shared/printable'
import { sentTextOf } from '../../model/placedComment'
import { optionOf } from './actions'
import { AnswerCheckError, useCheckAnswer } from './useCheckAnswer'

/** Why an answer was not signed or not kept to be sent. */
export function sendFailureText(t: Messages, failure: unknown): string {
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.desk.paper.cannotSign.unsupported : t.desk.paper.cannotSign.prompt
  if (failure instanceof AnswerCheckError) return failure.reason === 'otherAccount' ? t.desk.paper.sendFailed : t.desk.paper.answerCheck[failure.reason]
  return writeFailureText(t, t.desk.paper.sendFailed, failure)
}

/** Who gave an answer, and whether the request can be answered where that was. */
interface Giver {
  /** The account that was on the page as the answer was given. It is signed for that one or not at all. */
  account: string | undefined
  canAnswer?: (item: DeskItem) => boolean
}

/**
 * Signs an answer to a request on this device and hands it to the outbox, which sends it in the background: the request leaves the pile at once. `kept` is the whole draft, which comes back if the
 * answer is given up before the node took it. It fails, and nothing is sent, where this device does not sign it.
 */
export function useSendAnswer(): (item: DeskItem, draft: Draft, kept: Draft, giver: Giver) => Promise<KeptDecision> {
  const sign = useSignDecision()
  const checkAnswer = useCheckAnswer()
  const outbox = useOutbox()
  return useCallback(
    async (item, draft, kept, { account, canAnswer }) => {
      const option = optionOf(item, draft)
      const choiceLabel = option === undefined ? undefined : asGiven(option, 'text')
      const chosen = option === undefined ? {} : { choice: option.key, ...(choiceLabel === undefined ? {} : { choiceLabel }) }
      const signed = await sign({ org: item.view.org, team: item.view.team, answerWith: item.request.answerWith, title: asGiven(item.request, 'title') ?? item.request.title, text: sentTextOf(draft), ...chosen }, checkAnswer(item, account, canAnswer))
      const chosenLabel = option?.text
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
    [checkAnswer, outbox, sign],
  )
}
