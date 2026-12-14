import '../../../i18n/areas/pagePlaces'
import { useI18n } from '../../../i18n'
import { personOf } from '../../../people/viewer'
import { printable } from '../../../shared/printable'
import type { DeskItem } from '../../items'
import { placedOf } from './placedComment'
import type { Place } from './places'

interface PlacedPost {
  key: string
  place: Place
  who: string
  at: string
  body: string
}

/** The posts of a request's thread that are about a place of its page, oldest first, with who wrote each. */
export function placedPostsOf(item: DeskItem, viewerId: string, you: string): readonly PlacedPost[] {
  return (item.request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none */).flatMap((message, index) => {
    const { place, body } = placedOf(message.text)
    if (place === undefined) return []
    const who = message.by === viewerId ? you : (personOf(item.view, message.from)?.label ?? printable(message.from))
    return [{ key: `${index}-${message.at}`, place, who, at: message.at, body }]
  })
}

interface PlacesCommentsProps {
  item: DeskItem
  viewerId: string
  /** The places of the page as it is now; none until the relay listed them. */
  places: readonly Place[] | undefined
  /** Shows a place in the page; none when the page cannot be asked (its scripts do not run). */
  onShow: ((place: string) => void) | undefined
}

/** The comments on the page's places, by place: the page's places in its order, then the ones the page no longer has, each by the heading its comment's line names. */
export function PlacesComments({ item, viewerId, places, onShow }: PlacesCommentsProps) {
  const { t, fmt } = useI18n()
  const text = t.pagePlaces
  const posts = placedPostsOf(item, viewerId, t.desk.inbox.thread.you)
  if (posts.length === 0) return <p className="muted">{text.none}</p>
  // stand-in-ok(device): the places this device's relay listed of the page; before it lists them, the comments' places alone are in the order
  const ids = [...new Set([...(places ?? []).map((place) => place.id), ...posts.map((post) => post.place.id)])].filter((id) => posts.some((post) => post.place.id === id))
  return (
    <ul className="inbox-places">
      {ids.map((id) => {
        const current = places?.find((place) => place.id === id)
        const onThis = posts.filter((post) => post.place.id === id)
        const heading = current?.heading ?? onThis[0]?.place.heading ?? id
        return (
          <li key={id} className="inbox-place">
            <div className="inbox-place-head">
              <b>{printable(heading)}</b>
              {current === undefined ? <span className="muted small">{text.notInPage}</span> : onShow === undefined ? null : (
                <button type="button" className="btn quiet" onClick={() => onShow(id)}>
                  {text.show}
                </button>
              )}
            </div>
            <ol>
              {onThis.map((post) => (
                <li key={post.key} className="inbox-post">
                  <span className="inbox-who">
                    <b>{post.who}</b>
                    <span>{fmt.relative(post.at, t.time.justNow)}</span>
                  </span>
                  {post.body === '' ? null : <span className="inbox-post-text">{post.body}</span>}
                </li>
              ))}
            </ol>
          </li>
        )
      })}
    </ul>
  )
}
