import '@/i18n/areas/requestParts'
import { useEffect, useState } from 'react'
import { useI18n } from '@/i18n'
import { personOf } from '@/entities/person'
import { printable } from '@/shared/printable'
import { MessageRow } from '@/shared/ui/message-row'
import { PlainButton } from '@/shared/ui/plain-button'
import type { TeamView } from '@/api/teamview'
import type { DeskItem } from '@/entities/request'
import { namedIn } from '../../model/entries'
import { CardOf } from '../CardOf'
import { FirstPost } from './FirstPost'
import { commentId, type PlacedPost } from './places/posts'
import { Post } from './Post'
import type { QuotedBody } from './useQuotedWords'
import './feed.css'
import type { Place } from '@/shared/lib/placeId'

/** How many of the newest posts show before the older ones fold. */
const SHOWN = 6

/** What the posts are drawn from: an open request, or the request a recent decision answered, whose team's view may not have been read (its names are then the runtime's). */
export type FeedItem = Pick<DeskItem, 'key' | 'request' | 'drafter'> & { view: TeamView | undefined }

interface FeedProps {
  item: FeedItem
  viewerId: string
  /** The places of the request's page, as the page's relay listed them. */
  places?: readonly Place[] | undefined
  /** Shows a place in the page; none when the page cannot be asked (its scripts do not run). */
  onShow?: ((place: string) => void) | undefined
  /** The request's own text, whose words a post may quote. */
  quotedBody?: QuotedBody | undefined
  /** The request's page is drawn beside the posts, so the first post leaves it out. */
  isPageApart?: boolean
  /** Whether the list begins with the first explanation; without it the list is what was said after it. */
  hasFirst?: boolean
  /** The posts about a place, whose pins stand on the page; the one marked is drawn so, and its pin with it. */
  placed?: readonly PlacedPost[]
  marked?: string | undefined
  markedPlace?: string | undefined
  onMark?: ((key: string | undefined) => void) | undefined
}

const NONE_PLACED: readonly PlacedPost[] = []

/** The posts of a request, the oldest first (a post is the reader's own when its `by` is the reader's account id, their member id in every org), after the first explanation: what the author wrote at the start, then every reply and comment under it. */
export function Feed({ item, viewerId, places, onShow, quotedBody, isPageApart = false, hasFirst = true, placed = NONE_PLACED, marked, markedPlace, onMark }: FeedProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox.thread
  const [isOpen, setIsOpen] = useState(false)
  const { request } = item
  const messages = request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */
  const hidden = isOpen ? 0 : Math.max(0, messages.length - SHOWN)
  const shown = messages.slice(hidden)
  const whoIs = (from: string) => (item.view === undefined ? undefined : personOf(item.view, from))
  const nameOf = (from: string): string => whoIs(from)?.label ?? printable(from)
  const raisedBy = item.drafter?.label ?? printable(request.from)
  // A comment whose pin was pressed is shown, though it is among the older ones.
  const isMarkedFolded = placed.some((post) => post.key === marked && post.index < messages.length - SHOWN)
  useEffect(() => {
    if (isMarkedFolded) setIsOpen(true)
  }, [isMarkedFolded])
  const markedNumber = placed.find((post) => post.key === marked)?.number
  useEffect(() => {
    if (markedNumber === undefined) return
    // jsdom draws nothing and has no scrolling: there the comment is only marked.
    document.getElementById(commentId(markedNumber))?.scrollIntoView?.({ block: 'nearest' })
  }, [markedNumber, isOpen])
  return (
    <ol className="inbox-thread" aria-label={hasFirst ? t.requestParts.thread : t.requestParts.commentsLabel}>
      {hasFirst ? (
        <li className="inbox-post is-first" id={`first-post-${item.key}`}>
          <MessageRow isMine={false} isHeadSeen who={<CardOf isPressed who={namedIn(item.view, item.drafter)}>{raisedBy}</CardOf>} facts={<time dateTime={request.createdAt}>{fmt.relative(request.createdAt, t.time.justNow)}</time>}>
            <FirstPost request={request} author={raisedBy} isPageApart={isPageApart} />
          </MessageRow>
        </li>
      ) : null}
      {hidden > 0 ? (
        <li className="inbox-fold">
          <PlainButton look="outline" onClick={() => setIsOpen(true)}>
            {text.showOlder(hidden)}
          </PlainButton>
        </li>
      ) : isOpen && messages.length > SHOWN ? (
        <li className="inbox-fold">
          <PlainButton look="outline" onClick={() => setIsOpen(false)}>
            {text.foldOlder}
          </PlainButton>
        </li>
      ) : null}
      {shown.map((message, index) => {
        const pinned = placed.find((post) => post.index === hidden + index)
        const isMine = message.by === viewerId
        return (
          <Post
            key={`${hidden + index}-${message.at}-${message.from /* shown-ok(key): the key of a row, never drawn */}`}
            message={message}
            isMine={isMine}
            who={
              isMine ? text.you : (
                <CardOf isPressed who={namedIn(item.view, whoIs(message.from /* shown-ok(lookup): the name whose person is looked for */), message.by)}>
                  {nameOf(message.from /* shown-ok(passed): `nameOf` draws it as the person's label or through `printable(` */)}
                </CardOf>
              )
            }
            chosen={message.choice === undefined ? undefined : (request.options.find((option) => option.key === message.choice)?.text ?? message.choice)}
            pinned={pinned}
            isMarked={pinned !== undefined && (pinned.key === marked || pinned.place.id === markedPlace)}
            onMark={onMark}
            places={places}
            onShow={onShow}
            quotedBody={quotedBody}
          />
        )
      })}
    </ol>
  )
}
