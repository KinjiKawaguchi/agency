import '@/i18n/areas/talk'
import { createContext, useContext, useRef, useState, type ReactNode } from 'react'
import type { ConversationAnswer } from '@/api/conversationAnswers'
import { useDeviceCustody, useSigningState } from '@/device/signingState'
import { messageTextProblem } from '@/device/messageText'
import { useSignMessage } from '@/device/useSignMessage'
import { participantEntry, useTalkableAgents } from '@/entities/conversation'
import { useI18n } from '@/i18n'
import { messageKey } from '@/outbox/entry'
import { useOutbox } from '@/outbox/OutboxProvider'
import { PlainButton } from '@/shared/ui/plain-button'
import { stopListening } from '@/shared/voice'
import { custodyNote } from '../model/custodyNote'
import '@/i18n/areas/chatState'

type Target = Pick<ConversationAnswer, 'org' | 'team' | 'talkWith' | 'label' | 'teamLabel'> & { isReading: boolean }
type Attempt = { text: string; fromDraft: boolean }

function useSending({ org, team, talkWith, label, teamLabel, isReading }: Target) {
  const { t } = useI18n()
  const outbox = useOutbox()
  const sign = useSignMessage()
  const signing = useSigningState(org)
  const agent = participantEntry(useTalkableAgents(), org, team, talkWith)
  const note = custodyNote(agent, useDeviceCustody(org))
  const isClosed = note?.kind === 'off' || note?.kind === 'takes'
  const busy = useRef(false)
  const [isSigning, setSigning] = useState(false)
  const [failed, setFailed] = useState<{ target: string; attempt: Attempt; error: unknown }>()
  const target = JSON.stringify([org, team, talkWith])
  // A send can finish before the thread first appears. Its refusal is new even on the first read.
  const [early, setEarly] = useState<{ target: string; ids: ReadonlySet<string> }>()
  if (early !== undefined && early.target !== target) setEarly(undefined)
  const canSign = !isClosed && !isSigning && !outbox.isPaused && signing === 'ready'
  const send = async (attempt: Attempt): Promise<boolean> => {
    if (busy.current || !canSign || messageTextProblem(attempt.text) !== null) return false
    stopListening()
    busy.current = true
    setSigning(true)
    setFailed(undefined)
    try {
      const signed = await sign({ org, team, to: talkWith, text: attempt.text.trim() })
      const { id, text } = signed.body
      outbox.enqueue({
        kind: 'message', id, org, team, itemKey: messageKey(org, team, id),
        itemTitle: t.talk.composer.messageTo(label), text, draft: { text, choice: null },
        signed, talkWith, agentLabel: label, createdAt: new Date().toISOString(), attempts: 0, phase: 'sending',
      })
      // stand-in-ok(device): IDs enqueued by this page before the first read of the conversation
      if (isReading) setEarly((previous) => ({ target, ids: new Set([...(previous?.ids ?? []), id]) }))
      return true
    } catch (error) {
      setFailed({ target, attempt, error })
      return false
    } finally {
      busy.current = false
      setSigning(false)
    }
  }
  return { signing, note, sentBeforeRead: early?.ids, teamLabel, canSign, isSigning, isPaused: outbox.isPaused, send, failed: failed?.target === target ? failed : undefined }
}

const Sending = createContext<ReturnType<typeof useSending> | undefined>(undefined)

/** The thread and the box share a single signing attempt. Sending a copy never takes anything from the draft. */
export function SendingProvider({ conversation, children }: { conversation: Target; children: ReactNode }) {
  return <Sending.Provider value={useSending(conversation)}>{children}</Sending.Provider>
}

export function useMessageSending() {
  const sending = useContext(Sending)
  if (sending === undefined) throw new Error('A message needs an open conversation')
  return sending
}

export function SendAgain({ text }: { text: string }) {
  const { t } = useI18n()
  const { canSign, send } = useMessageSending()
  return (
    <PlainButton look="outline" disabled={!canSign || messageTextProblem(text) !== null} onClick={() => void send({ text, fromDraft: false })}>
      {t.chatState.sendAgain}
    </PlainButton>
  )
}
