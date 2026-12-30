import type { KeptDecision } from '@/outbox/entry'
import { useCallback, useEffect, useRef, useState } from 'react'
import { useI18n } from '@/i18n'
import { EMPTY_DRAFT, draftFromKept, givenBack, draftOf, withDraft, withoutDraft, type Draft, useStoredDrafts } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { setConfirmBefore, shouldConfirm, useConfirmBefore } from '@/features/confirm-before'
import { writeFailureText } from '@/api/writeFailure'
import { CannotSignError, type SignedDecision, useSignDecision, useSigningState } from '@/device/useDecide'
import type { Messages } from '@/i18n/en'
import { requestKey } from '@/api/teams'
import { behaviorOf } from '@/outbox/kinds'
import { useOutbox } from '@/outbox/OutboxProvider'
import { useToast } from '@/shared/Toasts'
import type { ConfirmSendProps } from './ConfirmSend'
import { explanationKey } from '../request/explanation/explanationKey'
import { useExplanationWatch } from '../request/explanation/useExplanationWatch'
import { useRichRequests } from '../request/explanation/useRichRequests'
import { sentTextOf } from '../../model/placedComment'
import { asGiven } from '@/shared/printable'
import { stopListening } from '@/shared/voice'

/** The option the draft picked, with its label as the node gave it (what is sent back is never the shown form). */
function chosenOf(item: DeskItem, draft: Draft): { choice?: string; choiceLabel?: string } {
  if (draft.choice === null) return {}
  const option = item.request.options.find((one) => one.key === draft.choice)
  // Stryker disable next-line ConditionalExpression: a draft holds a key of the request's own options (the box offers no other), so the option is always found
  const label = option === undefined ? undefined : asGiven(option, 'text')
  // Stryker disable next-line ConditionalExpression: an `undefined` label and an absent one are the same to what signs it
  return { choice: draft.choice, ...(label === undefined ? {} : { choiceLabel: label }) }
}

function sendFailureText(t: Messages, failure: unknown): string {
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.desk.paper.cannotSign.unsupported : t.desk.paper.cannotSign.prompt
  return writeFailureText(t, t.desk.paper.sendFailed, failure)
}

function keptAnswer(item: DeskItem, kept: Draft, draft: Draft, signed: SignedDecision): KeptDecision {
  // Stryker disable next-line ConditionalExpression,OptionalChaining: a key that is not an option's finds none, as an absent key does, and a chosen key is always an option's
  const chosenLabel = draft.choice === null ? undefined : item.request.options.find((one) => one.key === draft.choice)?.text
  // The decision is signed and kept: the request leaves the pile at once, and the answer goes in the background.
  return {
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
}

function useSend(onMade: (item: DeskItem, draft: Draft, kept: KeptDecision, asComment: boolean) => void) {
  const { t } = useI18n()
  const sign = useSignDecision()
  const outbox = useOutbox()
  const toast = useToast()
  const [drafts, setDrafts, draftStorage] = useStoredDrafts()
  // The requests being signed at this moment: a second press on one of them does nothing. It is not drawn: signing takes a moment and holds nothing up.
  const signingNow = useRef(new Set<string>())
  // A decision the owner gives up before the node took it comes back on the pile with what was typed.
  // Stryker disable next-line ArrayDeclaration: the outbox's `onDiscard` keeps its listeners in a ref, so the one registered first still hears every discard
  useEffect(() => outbox.onDiscard((entry) => (behaviorOf(entry).draftReturnsTo === 'desk' ? setDrafts((now) => withDraft(now, entry.itemKey, givenBack(draftOf(now, entry.itemKey), draftFromKept(entry.draft)))) : undefined)), [outbox])

  const send = useCallback(
    async (item: DeskItem, asComment: boolean) => {
      // Stryker disable next-line ConditionalExpression: every caller sends an item it has just checked with `canDecide`; this stops one that stopped being the viewer's while the confirmation was up
      if (!canDecide(item)) return
      // A comment decides nothing: what was picked is left out of it, and stays in the draft.
      const kept = draftOf(drafts, item.key)
      const draft = asComment ? { ...kept, choice: null } : kept
      // Stryker disable next-line all: the box's buttons and the keys send only what `actionsOf` says is ready, so nothing reaches this last guard
      const hasAnswer = draft.text.trim() !== '' || draft.choice !== null
      // Stryker disable next-line all: the box's buttons and the keys send only what `actionsOf` says is ready, so nothing reaches this last guard
      if (!hasAnswer) return toast(item.request.kind === 'pendingDecision' ? t.desk.paper.needDecision : t.desk.paper.needAnswer, 'error')
      if (signingNow.current.has(item.key)) return
      signingNow.current.add(item.key)
      try {
        const chosen = chosenOf(item, draft)
        const signed = await sign({ org: item.view.org, team: item.view.team, answerWith: item.request.answerWith, title: asGiven(item.request, 'title') ?? item.request.title, text: sentTextOf(draft), ...chosen })
        const decision = keptAnswer(item, kept, draft, signed)
        outbox.enqueue(decision)
        setDrafts((current) => withoutDraft(current, item.key))
        onMade(item, draft, decision, asComment)
      } catch (failure) {
        toast(sendFailureText(t, failure), 'error')
      } finally {
        signingNow.current.delete(item.key)
      }
    },
    [drafts, onMade, outbox, sign, t, toast],
  )

  return { drafts, setDrafts, draftStorage, send }
}

function useShownExplanation(current: DeskItem | undefined) {
  // What the owner has been shown of the open request's explanation: a replaced one is shown before they decide, and holds what sends until they have read it.
  const explanation = current?.request.explanation
  // Stryker disable next-line ConditionalExpression: the open request's own view (`InboxItem`) and its first post ask the same question of the same cache, so the answer is there whether or not this page asks
  const isRich = useRichRequests(explanation !== undefined)
  return useExplanationWatch(`${current?.key}|${isRich}`, explanationKey(isRich ? explanation : undefined))
}

/** One draft and one confirmation for the request on screen, whether it stands in the inbox or beside another page. */
export function useDecision(current: DeskItem | undefined, onMade: (item: DeskItem, draft: Draft, kept: KeptDecision, asComment: boolean) => void) {
  const { drafts, setDrafts, draftStorage, send } = useSend(onMade)
  const draft = current === undefined ? EMPTY_DRAFT : draftOf(drafts, current.key)
  const isConfirmBefore = useConfirmBefore()
  const [confirming, setConfirming] = useState<{ key: string; asComment: boolean } | null>(null)
  // The confirmation is about the open request and ends with it, whether another was opened or this one left the list: the check for a replaced explanation is the open request's.
  // Stryker disable next-line StringLiteral: with no request open nothing reads the signing state, so the org it is asked for can be any
  const signing = useSigningState(current?.view.org ?? '' /* stand-in-ok(routing): which org signs for the open request; there is none when no request is open */)
  const watching = useShownExplanation(current)
  const isCurrent = current !== undefined && confirming?.key === current.key && canDecide(current) && !watching.isHeld
  if (confirming !== null && !isCurrent) setConfirming(null)

  /** What pressing the button to decide does: asks first while the confirmation is on, and signs and sends at once when it is off. A comment decides nothing and is sent at once. */
  const requestSend = (asComment: boolean): void => {
    if (current === undefined || confirming !== null) return
    // What is sent, or confirmed before it is, is what the field holds now: a voice still listening (the keys send from anywhere) stops and drops what is not finished.
    stopListening()
    // A replaced explanation holds what sends until it is read.
    if (watching.isHeld) return
    // A comment decides nothing and is sent at once; the first send after a replaced explanation was read is confirmed whatever the setting says.
    if (!shouldConfirm(isConfirmBefore && !asComment, watching.isConfirmationForced)) return void send(current, asComment)
    watching.confirmationAsked()
    setConfirming({ key: current.key, asComment })
  }

  const isConfirmingComment = confirming?.asComment === true
  const confirm: ConfirmSendProps | null = !isCurrent ? null : {
    item: current,
    draft: isConfirmingComment ? { ...draft, choice: null } : draft,
    onCancel: () => setConfirming(null),
    onSend: (skipNext) => {
      setConfirming(null)
      // A replacement holds the question as well as the control that requested it.
      if (watching.isHeld) return
      if (skipNext) setConfirmBefore(false)
      void send(current, isConfirmingComment)
    },
  }
  const change = (patch: Partial<Draft>) => {
    if (current !== undefined) setDrafts((now) => withDraft(now, current.key, patch))
  }
  return { draftStorage, draft, change, confirm, requestSend, watching, signing }
}
