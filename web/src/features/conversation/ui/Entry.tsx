import { lazy, Suspense } from 'react'
import type { ConversationAnswer, ShownItem } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { Bubble, BubbleContent } from '@/shared/ui/bubble'
import { askAgain } from '@/shared/lib/loading'
import { refusalOf } from '../model/refusalOf'
import { writeAgain } from '../model/writeAgain'
import { RefusalLine } from './refusal/RefusalLine'
import { OwnText, Said } from './Said'
import { LaterState } from './states/LaterState'
import './thread.css'
import '@/i18n/areas/talk'

/** The Markdown renderer is large and only needed once a reply is shown. */
const Markdown = lazy(() => askAgain(() => import('@/markdown/Markdown')).then((module) => ({ default: module.Markdown })))

/** After this long a delivered message with no reply says so, in words and never as a failure. */
const NO_REPLY_AFTER_MS = 24 * 60 * 60 * 1000

interface EntryProps<Item extends ShownItem = ShownItem> {
  entry: Item
  conversation: ConversationAnswer
  isAfterPause: boolean
  /** It came while the chat was open: a reply then fades in. */
  isComing?: boolean
}

/** An entry of the conversation as the node holds it: the owner's message, the agent's reply, or a reply held back. */
export function Entry({ entry, isComing = false, ...rest }: EntryProps) {
  if (entry.kind === 'message') return <OwnEntry entry={entry} {...rest} />
  return <AgentEntry entry={entry} isComing={isComing} {...rest} />
}

type OwnItem = Extract<ShownItem, { kind: 'message' }>

function OwnEntry({ entry, conversation, isAfterPause }: EntryProps<OwnItem>) {
  const { t } = useI18n()
  const line = lineOf(t, entry, conversation)
  return (
    <li className="talk-item is-mine">
      <Said who={t.talk.youWrote} isMine at={entry.at} isAfterPause={isAfterPause}>
        <OwnText text={entry.text} waiting={waitingOf(t, entry, conversation)} />
        {line === undefined ? null : <p className={`talk-status is-${entry.state}`}>{line}</p>}
        {entry.state === 'expired' || entry.state === 'refused' ? (
          // The line stays as the record of what happened; an expired message's words go back into the box as a new message.
          <RefusalLine
            state={entry.state}
            refusal={entry.state === 'expired' ? { kind: 'expired' } : refusalOf(entry.reason)}
            onWriteAgain={() => writeAgain({ org: conversation.org, team: conversation.team, talkWith: conversation.talkWith, text: entry.text })}
          />
        ) : null}
      </Said>
    </li>
  )
}

function AgentEntry({ entry, conversation, isAfterPause, isComing }: EntryProps<Exclude<ShownItem, OwnItem>>) {
  const { t } = useI18n()
  const said = { who: t.talk.replyFrom(conversation.label), isMine: false, at: entry.at, isAfterPause }
  if (entry.kind === 'held') {
    // A reply held back is drawn by the page, never by the agent's words: a frame and an icon that a reply's text cannot make, whatever it says.
    return (
      <li className={`talk-item is-agent is-held${isComing ? ' is-coming' : ''}`}>
        <Said {...said}>
          <LaterState>{({ HeldLine }) => <HeldLine />}</LaterState>
        </Said>
      </li>
    )
  }
  return (
    <li className={`talk-item is-agent${isComing ? ' is-coming' : ''}`}>
      <Said {...said} note={entry.isWrittenAgain === true ? t.talk.writtenAgain : undefined}>
        <Bubble variant="ghost">
          <BubbleContent className="talk-reply">
            <Suspense fallback={<p className="muted">{t.app.loading}</p>}>
              <Markdown source={entry.text} />
            </Suspense>
          </BubbleContent>
        </Bubble>
      </Said>
    </li>
  )
}

/** What a message that waits for its agent waits for, and what comes of it when the agent does not start. */
function waitingOf(t: Messages, message: OwnItem, conversation: ConversationAnswer): { state: 'queued'; what: string; why: string } | undefined {
  if (message.state !== 'queued') return undefined
  const words = t.talk.message
  const what = words.queued(conversation.label)
  return { state: 'queued', what, why: conversation.state === 'away' ? words.queuedAway(conversation.label) : what }
}

/**
 * What the line under a message of the owner's says, in the glossary's words: nothing for a delivered one (it shows as written, as every message does at once), "no reply yet"
 * for a delivered one that has waited a day, and that it is not known where one of another state is. One that waits says so in its own mark, and one that did not arrive
 * has a line of its own (`RefusalLine`).
 */
function lineOf(t: Messages, message: OwnItem, conversation: ConversationAnswer): string | undefined {
  if (message.state === 'unknown') return t.talk.message.unknown
  if (message.state !== 'delivered') return undefined
  const isAnswered = conversation.entries.some((entry) => entry.kind !== 'message' && entry.inReplyTo.includes(message.id))
  const hasWaitedADay = Date.now() - Date.parse(message.at) > NO_REPLY_AFTER_MS
  return isAnswered || !hasWaitedADay ? undefined : t.talk.noReplyYet
}
