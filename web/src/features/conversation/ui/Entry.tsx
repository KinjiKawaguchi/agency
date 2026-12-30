import '@/i18n/areas/chatState'
import { lazy, Suspense, useState } from 'react'
import type { ConversationAnswer, ShownItem } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { Bubble, BubbleContent } from '@/shared/ui/bubble'
import { askAgain } from '@/shared/lib/loading'
import { refusalOf } from '../model/refusalOf'
import { writeAgain } from '../model/writeAgain'
import { RefusalLine } from './refusal/RefusalLine'
import { SendAgain } from './Sending'
import { RequestMentions } from './RequestMentions'
import { NotGone, OwnText, Said } from './Said'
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
  unread?: number | undefined
}

/** An entry of the conversation as the node holds it: the owner's message, the agent's reply, or a reply held back. */
export function Entry({ entry, isComing = false, ...rest }: EntryProps) {
  if (entry.kind === 'message') return <OwnEntry entry={entry} isComing={isComing} {...rest} />
  return <AgentEntry entry={entry} isComing={isComing} {...rest} />
}

type OwnItem = Extract<ShownItem, { kind: 'message' }>

function OwnEntry({ entry, conversation, isAfterPause, isComing }: EntryProps<OwnItem>) {
  const { t } = useI18n()
  const { state } = entry
  const failed = state === 'expired' || state === 'refused'
  const [wasFailed] = useState(!isComing && failed)
  const showAgain = hasNoReply(entry, conversation)
  return (
    <li className="talk-item is-mine">
      <Said who={t.talk.youWrote} isMine at={entry.at} isAfterPause={isAfterPause}>
        <OwnText text={entry.text} waiting={waitingOf(t, entry, conversation)} />
        <RequestMentions text={entry.text} />
        {showAgain ? (
          <div className="talk-refusal">
            <NotGone state="waiting" what={t.talk.noReplyYet}>{t.chatState.noReplyWhy}</NotGone>
            <SendAgain text={entry.text} />
          </div>
        ) : null}
        {failed ? (
          // The line stays as the record of what happened; an expired message's words go back into the box as a new message.
          <RefusalLine
            announce={!wasFailed}
            state={state}
            text={entry.text}
            refusal={state === 'expired' ? { kind: 'expired' } : entry.code === 'agentGone' ? { kind: entry.code } : refusalOf(entry.reason)}
            onWriteAgain={() => writeAgain({ org: conversation.org, team: conversation.team, talkWith: conversation.talkWith, text: entry.text })}
          />
        ) : null}
      </Said>
    </li>
  )
}

function AgentEntry({ entry, conversation, isAfterPause, isComing, unread }: EntryProps<Exclude<ShownItem, OwnItem>>) {
  const { t } = useI18n()
  const said = { who: t.talk.replyFrom(conversation.label), isMine: false, at: entry.at, isAfterPause, unread }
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
        <RequestMentions text={entry.text} />
      </Said>
    </li>
  )
}

/** What a message that waits for its agent waits for, and what comes of it when the agent does not start. */
function waitingOf(t: Messages, message: OwnItem, conversation: ConversationAnswer): { state: 'queued' | 'unknown'; what: string; why: string } | undefined {
  if (message.state === 'unknown') return { state: 'unknown', what: t.talk.message.unknown, why: t.chatState.unknownWhy }
  if (message.state !== 'queued') return undefined
  // Queued covers both hops. Only the agent’s own state tells us it is away.
  if (conversation.state === 'away') return { state: 'queued', what: t.chatState.queued(conversation.label), why: t.chatState.queuedAway }
  return { state: 'queued', what: t.chatState.checking, why: t.chatState.checkingWhy(conversation.label) }
}

function hasNoReply(message: OwnItem, conversation: ConversationAnswer): boolean {
  if (message.state !== 'delivered') return false
  const isAnswered = conversation.entries.some((entry) => entry.kind !== 'message' && entry.inReplyTo.includes(message.id))
  return !isAnswered && Date.now() - Date.parse(message.at) >= NO_REPLY_AFTER_MS
}
