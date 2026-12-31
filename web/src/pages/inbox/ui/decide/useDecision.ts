import type { KeptDecision } from '@/outbox/entry'
import { useSendAnswer, sendFailureText } from './useSendAnswer'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { answerKey } from '@/api/teams'
import { useI18n } from '@/i18n'
import { EMPTY_DRAFT, afterDraftSent, draftFromKept, givenBack, draftOf, withDraft, withoutDraft, type Draft, useStoredDrafts } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { setConfirmBefore, shouldConfirm, useConfirmBefore } from '@/features/confirm-before'
import { useSigningState } from '@/device/useDecide'
import { behaviorOf } from '@/outbox/kinds'
import { useOutbox } from '@/outbox/OutboxProvider'
import { useToast } from '@/shared/Toasts'
import type { ConfirmSendProps } from './ConfirmSend'
import { useExplanationWatch } from '../request/explanation/useExplanationWatch'
import { useRichRequests } from '../request/explanation/useRichRequests'
import { stopListening } from '@/shared/voice'
import { requestWords } from '../../model/requestWords'
import { actionsOf, optionOf, type SendRequest } from './actions'

function useSend(onMade: (item: DeskItem, draft: Draft, kept: KeptDecision, asComment: boolean) => void) {
  const { t } = useI18n()
  const sendAnswer = useSendAnswer()
  const outbox = useOutbox()
  const toast = useToast()
  const [drafts, setDrafts, draftStorage] = useStoredDrafts()
  // The requests being signed at this moment: a second press on one of them does nothing. It is not drawn: signing takes a moment and holds nothing up.
  const signingNow = useRef(new Set<string>())
  // A decision the owner gives up before the node took it comes back on the pile with what was typed.
  // Stryker disable next-line ArrayDeclaration: the outbox's `onDiscard` keeps its listeners in a ref, so the one registered first still hears every discard
  useEffect(() => outbox.onDiscard((entry) => (behaviorOf(entry).draftReturnsTo === 'desk' ? setDrafts((now) => withDraft(now, entry.itemKey, givenBack(draftOf(now, entry.itemKey), draftFromKept(entry.draft)))) : undefined)), [outbox])

  const send = useCallback(
    async (item: DeskItem, asComment: boolean, shownText?: string) => {
      // Stryker disable next-line ConditionalExpression: every caller sends an item it has just checked with `canDecide`; this stops one that stopped being the viewer's while the confirmation was up
      if (!canDecide(item)) return
      // A comment decides nothing: what was picked is left out of it, and stays in the draft.
      const saved = draftOf(drafts, item.key)
      const kept = shownText === undefined ? saved : { ...saved, text: shownText }
      const draft = asComment || optionOf(item, kept) === undefined ? { ...kept, choice: null } : kept
      const actions = actionsOf(item, draft)
      if (!(asComment ? actions.isCommentReady : actions.isPrimaryReady)) return toast(item.request.kind === 'pendingDecision' ? t.desk.paper.needDecision : t.desk.paper.needAnswer, 'error')
      if (signingNow.current.has(item.key)) return
      signingNow.current.add(item.key)
      try {
        const decision = await sendAnswer(item, draft, kept)
        setDrafts((current) => afterDraftSent(current, item.key, kept))
        onMade(item, draft, decision, asComment)
      } catch (failure) {
        toast(sendFailureText(t, failure), 'error')
      } finally {
        signingNow.current.delete(item.key)
      }
    },
    [drafts, onMade, sendAnswer, t, toast],
  )

  return { drafts, setDrafts, draftStorage, send }
}

function useShownExplanation(current: DeskItem | undefined) {
  // What the owner has been shown of the open request's explanation: a replaced one is shown before they decide, and holds what sends until they have read it.
  const explanation = current?.request.explanation
  // Stryker disable next-line ConditionalExpression: the open request's own view (`InboxItem`) and its first post ask the same question of the same cache, so the answer is there whether or not this page asks
  const isRich = useRichRequests(explanation !== undefined)
  return useExplanationWatch(`${current?.key}|${isRich}`, current === undefined ? 'null' : requestWords(current.request, isRich))
}

/** One draft and one confirmation for the request on screen, whether it stands in the inbox or beside another page. */
export function useDecision(current: DeskItem | undefined, onMade: (item: DeskItem, draft: Draft, kept: KeptDecision, asComment: boolean) => void) {
  const { t } = useI18n()
  const toast = useToast()
  const { drafts, setDrafts, draftStorage, send } = useSend(onMade)
  const recovered = useRef(new Set<string>())
  const recoverDraft = (key: string, draft: Draft, id: string): void => {
    if (recovered.current.has(id)) return
    recovered.current.add(id)
    setDrafts((now) => new Map([...now, [key, givenBack(draftOf(now, key), draft)]]))
  }
  const currentKey = current?.key
  const recoveredKey = current === undefined ? undefined : answerKey(current.view, current.request.answerWith)
  useLayoutEffect(() => {
    if (currentKey === undefined || recoveredKey === undefined || !drafts.has(recoveredKey)) return
    setDrafts((now) => {
      const held = now.get(recoveredKey)
      if (held === undefined) return now
      return new Map([...withoutDraft(now, recoveredKey), [currentKey, givenBack(draftOf(now, currentKey), held)]])
    })
  }, [currentKey, drafts, recoveredKey, setDrafts])
  const stored = current === undefined ? EMPTY_DRAFT : draftOf(drafts, current.key)
  const draft = current === undefined || stored.choice === null || optionOf(current, stored) !== undefined ? stored : { ...stored, choice: null }
  const isConfirmBefore = useConfirmBefore()
  const [confirming, setConfirming] = useState<{ key: string; words: string; asComment: boolean; text?: string } | null>(null)
  // The confirmation is about the open request and ends with it, whether another was opened or this one left the list: the check for a replaced explanation is the open request's.
  // Stryker disable next-line StringLiteral: with no request open nothing reads the signing state, so the org it is asked for can be any
  const signing = useSigningState(current?.view.org ?? '' /* stand-in-ok(routing): which org signs for the open request; there is none when no request is open */)
  const watching = useShownExplanation(current)
  const wordsChanged = current !== undefined && confirming?.key === current.key && confirming.words !== requestWords(current.request)
  const isCurrent = current !== undefined && confirming?.key === current.key && canDecide(current) && !watching.isHeld && !wordsChanged
  useEffect(() => {
    if (confirming === null || isCurrent) return
    setConfirming(null)
    if (wordsChanged && !watching.isHeld) toast(t.desk.paper.answerCheck.changed, 'error')
  }, [confirming, isCurrent, t, toast, watching.isHeld, wordsChanged])

  /** What pressing the button to decide does: asks first while the confirmation is on, and signs and sends at once when it is off. A comment decides nothing and is sent at once. */
  const requestSend: SendRequest = (asComment, shownText) => {
    if (current === undefined || confirming !== null) return
    // Stop recognition once the composer has captured its displayed words.
    stopListening()
    // A replaced explanation holds what sends until it is read.
    if (watching.isHeld) return
    if (shownText !== undefined) setDrafts((now) => withDraft(now, current.key, { text: shownText }))
    // A comment decides nothing and is sent at once; the first send after a replaced explanation was read is confirmed whatever the setting says.
    if (!shouldConfirm(isConfirmBefore && !asComment, watching.isConfirmationForced)) return void send(current, asComment, shownText)
    setConfirming({ key: current.key, words: requestWords(current.request), asComment, text: shownText })
  }

  const isConfirmingComment = confirming?.asComment === true
  const shown = confirming?.text === undefined ? draft : { ...draft, text: confirming.text }
  const confirm: ConfirmSendProps | null = !isCurrent ? null : {
    item: current,
    draft: isConfirmingComment ? { ...shown, choice: null } : shown,
    onCancel: () => {
      setConfirming(null)
      watching.confirmationAsked()
    },
    onSend: (skipNext) => {
      setConfirming(null)
      // A replacement holds the question as well as the control that requested it.
      if (watching.isHeld) return
      watching.confirmationAsked()
      if (skipNext) setConfirmBefore(false)
      void send(current, isConfirmingComment, confirming?.text)
    },
  }
  const change = (patch: Partial<Draft>) => {
    if (current !== undefined) setDrafts((now) => withDraft(now, current.key, patch))
  }
  return { drafts, setDrafts, draftStorage, draft, change, confirm, requestSend, watching, signing, recoverDraft }
}
