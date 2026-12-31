import type { ReactNode } from 'react'
import { Bubble, BubbleContent } from './bubble'
import { Message, MessageContent } from './message'
import { cn } from './plain-cn'
import './message-row.css'

interface MessageRowProps {
  /** It is the reader's own: it stands at the right, and its side says who wrote it. */
  isMine: boolean
  /** Whoever wrote it, as text or as the way to their card. A screen reader always hears it. */
  who: ReactNode
  /** What else is said of it after the name, each in an element of its own: the time, and what was chosen with it. */
  facts?: ReactNode
  /** The name and the facts are seen over the message, a dot between them. Without it only a screen reader has them. */
  isHeadSeen?: boolean
  /** What stands after them and is seen in any case, such as the place that the message is about. */
  beside?: ReactNode
  /** What the message says (`OwnWords`, `OthersWords`), and what stands under it. */
  children: ReactNode
}

/** One message of a chat or among the comments, at the side of whoever wrote it. It draws what it is given: whose it is, and how the time reads, the page says. */
function MessageRow({ isMine, who, facts, isHeadSeen = false, beside, children }: MessageRowProps) {
  return (
    <Message align={isMine ? 'end' : 'start'}>
      <MessageContent>
        <div data-slot="message-head" className={isHeadSeen ? 'is-seen' : beside === undefined ? 'sr-only' : undefined}>
          <span className={isHeadSeen ? 'message-facts' : 'sr-only'}>
            <span data-slot="message-who" className={isMine ? 'sr-only' : undefined}>{who}</span> {facts}
          </span>{' '}
          {beside}
        </div>
        {children}
      </MessageContent>
    </Message>
  )
}

interface OwnWordsProps {
  text: string
  /** It is not taken yet: its words are paler, and this names what it waits for. */
  waiting?: string | undefined
  /** What stands beside the bubble, such as the mark that says what it waits for. */
  beside?: ReactNode
}

/** The words of the reader's own message, as they were written, in a bubble. */
function OwnWords({ text, waiting, beside }: OwnWordsProps) {
  return (
    <div data-slot="own-words" data-waiting={waiting}>
      <Bubble variant="secondary">
        <BubbleContent className="message-text">{text}</BubbleContent>
      </Bubble>
      {beside}
    </div>
  )
}

/** The words of someone else's message, over the whole width: a text as it was written, or what the page made of it, such as its Markdown. */
function OthersWords({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <Bubble variant="ghost">
      <BubbleContent className={cn(typeof children === 'string' ? 'message-text' : undefined, className)}>{children}</BubbleContent>
    </Bubble>
  )
}

export { MessageRow, OwnWords, OthersWords }
