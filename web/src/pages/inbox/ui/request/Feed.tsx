import { useState } from 'react'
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
import type { Place } from '@/shared/lib/placeId'

/** A post's words, and the place of the page they are about: by its heading in the page as it is now, else by the heading its line names. */
function PostText({ text, places }: { text: string; places: readonly Place[] | undefined }) {
  const { t } = useI18n()
  const { place, body } = placedOf(text)
  const heading = place === undefined ? undefined : (places?.find((one) => one.id === place.id)?.heading ?? place.heading)
  return (
    <>
      {heading === undefined ? null : <span className="inbox-post-place">{t.desk.inbox.thread.aboutPlace(printable(heading))}</span>}
      {body === '' ? null : <span className="inbox-post-text">{body}</span>}
    </>
  )
}

/** How many of the newest posts show before the older ones fold. */
const SHOWN = 6

/** What the posts are drawn from: an open request, or the request a recent decision answered, whose team's view may not have been read (its names are then the runtime's). */
export type FeedItem = Pick<DeskItem, 'key' | 'request' | 'drafter'> & { view: TeamView | undefined }

/** The posts of a request, the newest first (a post is the reader's own when its `by` is the reader's account id, their member id in every org), with the first explanation last as the first post: what the author wrote at the start, then every reply and comment above it. */
export function Feed({ item, viewerId, places, isPageApart = false }: { item: FeedItem; viewerId: string; places?: readonly Place[] | undefined; isPageApart?: boolean }) {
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
  const jumpToFirst = (): void => {
    // Stryker disable next-line OptionalChaining: the first post is drawn in the same list as the button that asks for it, so it is always found; a browser without `scrollIntoView` or `matchMedia` is left alone, which Feed.test.tsx tries
    document.getElementById(firstId)?.scrollIntoView?.({ behavior: window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true ? 'auto' : 'smooth', block: 'start' })
  }
  return (
    <ol className="inbox-thread" aria-label={text.label}>
      {messages.length > SHOWN ? (
        <li className="inbox-fold">
          <PlainButton look="ghost" onClick={jumpToFirst}>
            {text.jumpToFirst}
          </PlainButton>
        </li>
      ) : null}
      {shown.map((message, index) => (
        <li key={`${index}-${message.at}-${message.from /* shown-ok(key): the key of a row, never drawn */}`} className={`inbox-post${message.by === undefined ? '' : ' is-owner'}`}>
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
          <PostText text={message.text} places={places} />
        </li>
      ))}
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
      <li className="inbox-post is-first" id={firstId}>
        <span className="inbox-who">
          <CardOf isPressed who={namedIn(item.view, item.drafter)}>
            <b>{raisedBy}</b>
          </CardOf>
          <span>{fmt.relative(request.createdAt, t.time.justNow)}</span>
        </span>
        <FirstPost request={request} author={raisedBy} isPageApart={isPageApart} />
      </li>
    </ol>
  )
}
