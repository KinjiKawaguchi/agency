import { useRef, useState } from 'react'
import type { ConversationAnswer } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import type { KeptMessage } from '@/entities/outbox'
import { PlainButton } from '@/shared/ui/plain-button'
import { isAfterPause } from '../model/pauses'
import { Entry } from './Entry'
import { useMessageSending } from './Sending'
import { LaterState } from './states/LaterState'
import { KeptEntry } from './KeptEntry'
import './thread.css'
import '@/i18n/areas/talk'

/** How many of the newest entries show before the owner asks for the earlier ones. */
const SHOWN_AT_FIRST = 8

export type Opening = { id: string; count: number } | undefined

interface Props {
  conversation: ConversationAnswer
  opening: Opening
  /** The owner's messages that the conversation does not hold yet, after the ones it does. */
  kept: readonly KeptMessage[]
  /** Whether the owner asked for the earlier entries too. */
  isAllShown: boolean
  onShowAll: () => void
  /** Given the end of the thread, which takes no room: what the read mark waits to see on the screen. */
  onEnd: (end: HTMLLIElement | null) => void
}

/** The entries in the order of a chat, the oldest on top: the newest few at first, and all of them on ask. */
export function Thread({ conversation, opening, kept, isAllShown, onShowAll, onEnd }: Props) {
  const { t } = useI18n()
  const thread = useRef<HTMLOListElement>(null)
  const total = conversation.entries.length + kept.length
  // How many are folded is settled when the thread is first drawn: dropping the oldest one shown as a new one comes would move what is being read.
  const [foldedAtFirst] = useState(() => Math.max(0, total - SHOWN_AT_FIRST))
  const first = opening === undefined ? -1 : conversation.entries.findIndex((entry) => entry.id === opening.id)
  const hidden = isAllShown ? 0 : Math.min(foldedAtFirst, first < 0 ? total : first)
  const { sentBeforeRead } = useMessageSending()
  const [atFirst] = useState(() => new Set(conversation.entries.map((entry) => entry.id).filter((id) => !sentBeforeRead?.has(id))))
  const [keptAtFirst] = useState(() => new Set(kept.map((entry) => entry.id).filter((id) => !sentBeforeRead?.has(id))))
  const shownKept = kept.slice(Math.max(0, kept.length - (total - hidden)))
  const shownEntries = conversation.entries.slice(Math.max(0, conversation.entries.length - (total - hidden - shownKept.length)))
  const times = [...shownEntries.map((entry) => entry.at), ...shownKept.map((entry) => entry.createdAt)]
  const startsAt = (index: number): boolean => isAfterPause(times[index] as string, times[index - 1])
  const toFirst = (): void => {
    onShowAll()
    // Once the whole thread is drawn, its first entry is at the top of it.
    requestAnimationFrame(() => thread.current?.scrollIntoView?.({ block: 'start' }))
  }
  return (
    <>
      {hidden === 0 ? null : (
        <div className="talk-fold">
          <PlainButton look="outline" onClick={onShowAll}>{t.talk.earlier(String(hidden))}</PlainButton>
          <PlainButton look="ghost" onClick={toFirst}>{t.talk.toFirst}</PlainButton>
        </div>
      )}
      <ol ref={thread} className="talk-thread" aria-label={t.talk.conversationWith(conversation.label)}>
        {shownEntries.map((entry, index) => (
          <Entry key={entry.id} entry={entry} conversation={conversation} isAfterPause={startsAt(index)} isComing={!atFirst.has(entry.id)} unread={entry.id === opening?.id ? opening.count : undefined} />
        ))}
        {shownKept.map((entry, index) => (
          <KeptEntry key={entry.id} entry={entry} isComing={!keptAtFirst.has(entry.id)} isAfterPause={startsAt(shownEntries.length + index)} />
        ))}
        <li ref={onEnd} className="talk-end" aria-hidden="true" />
      </ol>
      {conversation.isAwaitingReply ? <LaterState>{({ Waiting }) => <Waiting />}</LaterState> : null}
    </>
  )
}
