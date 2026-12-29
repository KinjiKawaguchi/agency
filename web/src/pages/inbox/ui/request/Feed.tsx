import '@/i18n/areas/openRequest'
import '@/i18n/areas/pagePlaces'
import { useEffect, useState } from 'react'
import { useI18n } from '@/i18n'
import { personOf } from '@/people/viewer'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import type { TeamView } from '@/api/teamview'
import type { DeskItem } from '@/entities/request'
import { namedIn } from '../../model/entries'
import { placedOf } from '../../model/placedComment'
import { CardOf } from '../CardOf'
import { FirstPost } from './FirstPost'
import { commentId, type PlacedPost } from './places/posts'
import { PostText, type QuotedBody } from './PostText'
import type { Place } from '@/shared/lib/placeId'

/** The words of the page a post is about, quoted: by the heading of its place in the page as it is now, else by the heading its line names. They lead to the place, where the page can be asked to show it. */
function AboutPlace({ place, places, onShow }: { place: Place; places: readonly Place[] | undefined; onShow: ((place: string) => void) | undefined }) {
  const { t } = useI18n()
  const current = places?.find((one) => one.id === place.id)
  const quoted = t.openRequest.quoted(printable(current?.heading ?? place.heading))
  if (current !== undefined && onShow !== undefined) {
    return (
      <PlainButton look="bare" className="inbox-post-place" title={t.pagePlaces.show} onClick={() => onShow(place.id)}>
        {quoted}
      </PlainButton>
    )
  }
  // A page that was not read yet, or is not drawn, says nothing of whether it still has the place.
  const isGone = places !== undefined && current === undefined
  return (
    <span className="inbox-post-place" title={isGone ? t.pagePlaces.notInPage : undefined}>
      {quoted}
      {isGone ? <span className="sr-only"> {t.pagePlaces.notInPage}</span> : null}
    </span>
  )
}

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
  /** Whether the first explanation is the last of the list; without it the list is what was said after it. */
  hasFirst?: boolean
  /** The posts about a place, whose pins stand on the page; the one marked is drawn so, and its pin with it. */
  placed?: readonly PlacedPost[]
  marked?: string | undefined
  onMark?: ((key: string | undefined) => void) | undefined
}

const NONE_PLACED: readonly PlacedPost[] = []

/** The posts of a request, the newest first (a post is the reader's own when its `by` is the reader's account id, their member id in every org), with the first explanation last as the first post: what the author wrote at the start, then every reply and comment above it. */
export function Feed({ item, viewerId, places, onShow, quotedBody, isPageApart = false, hasFirst = true, placed = NONE_PLACED, marked, onMark }: FeedProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox.thread
  const [isOpen, setIsOpen] = useState(false)
  const { request } = item
  const messages = (request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */).toReversed()
  const shown = isOpen ? messages : messages.slice(0, SHOWN)
  const hidden = messages.length - shown.length
  const firstId = `first-post-${item.key}`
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
  const jumpToFirst = (): void => {
    // Stryker disable next-line OptionalChaining: the first post is drawn in the same list as the button that asks for it, so it is always found; a browser without `scrollIntoView` or `matchMedia` is left alone, which Feed.test.tsx tries
    document.getElementById(firstId)?.scrollIntoView?.({ behavior: window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true ? 'auto' : 'smooth', block: 'start' })
  }
  return (
    <ol className="inbox-thread" aria-label={hasFirst ? text.label : t.openRequest.commentsLabel}>
      {hasFirst && messages.length > SHOWN ? (
        <li className="inbox-fold">
          <PlainButton look="ghost" onClick={jumpToFirst}>
            {text.jumpToFirst}
          </PlainButton>
        </li>
      ) : null}
      {shown.map((message, index) => {
        const { place, body } = placedOf(message.text)
        const pinned = placed.find((post) => post.index === messages.length - 1 - index)
        return (
          <li
            key={`${index}-${message.at}-${message.from /* shown-ok(key): the key of a row, never drawn */}`}
            id={pinned === undefined ? undefined : commentId(pinned.number)}
            className={`inbox-post${message.by === undefined ? '' : ' is-owner'}${pinned !== undefined && pinned.key === marked ? ' is-marked' : ''}`}
            onPointerEnter={pinned === undefined ? undefined : () => onMark?.(pinned.key)}
            onPointerLeave={pinned === undefined ? undefined : () => onMark?.(undefined)}
          >
            <span className="inbox-who">
              {message.by === viewerId ? (
                <b>{text.you}</b>
              ) : (
                <CardOf isPressed who={namedIn(item.view, whoIs(message.from /* shown-ok(lookup): the name whose person is looked for */), message.by)}>
                  <b>{nameOf(message.from /* shown-ok(passed): `nameOf` draws it as the person's label or through `printable(` */)}</b>
                </CardOf>
              )}
              {message.choice === undefined ? null : <span>{text.chose(request.options.find((option) => option.key === message.choice)?.text ?? message.choice)}</span>}
              <span>{fmt.relative(message.at, t.time.justNow)}</span>
            </span>
            {place === undefined ? null : <AboutPlace place={place} places={places} onShow={onShow} />}
            {body === '' ? null : <PostText text={body} from={place === undefined ? quotedBody : undefined} />}
          </li>
        )
      })}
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
      {hasFirst ? (
        <li className="inbox-post is-first" id={firstId}>
          <span className="inbox-who">
            <CardOf isPressed who={namedIn(item.view, item.drafter)}>
              <b>{raisedBy}</b>
            </CardOf>
            <span>{fmt.relative(request.createdAt, t.time.justNow)}</span>
          </span>
          <FirstPost request={request} author={raisedBy} isPageApart={isPageApart} />
        </li>
      ) : null}
    </ol>
  )
}
