import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Bubble, BubbleContent } from '@/shared/ui/bubble'
import { Info } from '@/shared/ui/info'
import { Marker, MarkerContent } from '@/shared/ui/marker'
import { Message, MessageContent } from '@/shared/ui/message'
import { saidAt } from '../model/saidAt'
import './thread.css'
import '@/i18n/areas/talk'

interface SaidProps {
  who: string
  isMine: boolean
  at: string
  /** The entry was written after a pause: its time stands over it. */
  isAfterPause: boolean
  note?: string | undefined
  unread?: number | undefined
  children: ReactNode
}

/** What one entry says, at the side of whoever wrote it. Who that is and when are said to a screen reader; the eye has the side, and the time after a pause. */
export function Said({ who, isMine, at, isAfterPause, note, unread, children }: SaidProps) {
  const { fmt, locale, t } = useI18n()
  const time = <time className="talk-time" dateTime={at}>{saidAt(at, { fmt, locale })}</time>
  return (
    <div className="talk-entry-content">
      {isAfterPause ? (
        <Marker className="talk-pause">
          <MarkerContent>{time}</MarkerContent>
        </Marker>
      ) : null}
      {unread === undefined ? null : (
        <Marker className="talk-new-mark">
          <MarkerContent>{t.talk.newReplies(unread)}</MarkerContent>
        </Marker>
      )}
      <Message align={isMine ? 'end' : 'start'}>
        <MessageContent className="talk-body">
          <div className={note === undefined ? 'talk-h sr-only' : 'talk-h'}>
            <span className="talk-who sr-only">{who}</span> {isAfterPause ? null : <span className="sr-only">{time}</span>}
            {note === undefined ? null : <span className="muted talk-note">{note}</span>}
          </div>
          {children}
        </MessageContent>
      </Message>
    </div>
  )
}

interface OwnTextProps {
  text: string
  /** The message is not taken yet: what it waits for in a few words, and the whole of it. */
  waiting?: { state: 'queued' | 'sending' | 'unknown'; what: string; why: string } | undefined
}

/** The words of a message of the owner's. They are paler until the message is taken, and the ⓘ beside them says what it waits for. */
export function OwnText({ text, waiting, isPaused }: OwnTextProps & { isPaused?: boolean }) {
  const { t } = useI18n()
  return (
    <div className="talk-own" data-waiting={isPaused ? 'sending' : waiting?.state}>
      <Bubble variant="secondary">
        <BubbleContent className="talk-text">{text}</BubbleContent>
      </Bubble>
      {waiting === undefined ? null : (
        <span className="talk-own-mark">
          <span className="sr-only" role="status">{waiting.what}</span>
          <Info label={t.talk.more(waiting.what)}>
            <strong className="talk-why-title">{waiting.what}</strong>
            <span className={`talk-status is-${waiting.state}`}>{waiting.why}</span>
          </Info>
        </span>
      )}
    </div>
  )
}

interface NotGoneProps {
  /** Announce a new failure once, without reading out old failures when the chat opens. */
  announce?: boolean
  state: 'expired' | 'refused' | 'failed' | 'waiting'
  /** What happened, in a few words. */
  what: string
  /** Why. It is behind the ⓘ before the words, which is the line's one mark. */
  children: ReactNode
}

/** The line under a message that did not go or did not arrive. */
export function NotGone({ state, what, children, announce = false }: NotGoneProps) {
  const { t } = useI18n()
  return (
    <p className={`talk-status is-${state}`} role={state === 'waiting' ? 'status' : announce ? 'alert' : undefined}>
      <Info said={what} label={t.talk.more(what.trim())} isTrouble={state !== 'waiting'}>
        {children}
      </Info>
    </p>
  )
}
