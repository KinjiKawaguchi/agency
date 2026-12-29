import '@/i18n/areas/pagePlaces'
import { useI18n } from '@/i18n'
import { personOf } from '@/people/viewer'
import { printable } from '@/shared/printable'
import type { DeskItem } from '@/entities/request'
import { placedOf } from '../../../model/placedComment'
import type { Place } from '@/entities/explanation'

export interface PlacedPost {
  key: string
  /** The comment's number, from 1 for the oldest: the number of its pin on the page. */
  number: number
  place: Place
  who: string
  isMine: boolean
  at: string
  body: string
}

/** The posts of a request's thread that are about a place of its page, oldest first and numbered from 1, with who wrote each. */
export function placedPostsOf(item: DeskItem, viewerId: string, you: string): readonly PlacedPost[] {
  const placed = (item.request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none */).flatMap((message, index) => {
    const { place, body } = placedOf(message.text)
    if (place === undefined) return []
    const isMine = message.by === viewerId
    const who = isMine ? you : (personOf(item.view, message.from)?.label ?? printable(message.from))
    return [{ key: `${index}-${message.at}`, place, who, isMine, at: message.at, body }]
  })
  return placed.map((post, index) => ({ ...post, number: index + 1 }))
}

interface PlacesCommentsProps {
  posts: readonly PlacedPost[]
  /** The places of the page as it is now; none until the relay listed them. */
  places: readonly Place[] | undefined
  /** Shows a place in the page; none when the page cannot be asked (its scripts do not run). */
  onShow: ((place: string) => void) | undefined
  /** The comment whose pin was pressed or is pointed at: it is marked, and its pin with it. */
  marked: string | undefined
  onMark: (key: string | undefined) => void
}

/** The comments on the page's places, oldest first, each with the number of its pin, the heading of its place, who wrote it and when, and a way to show its place in the page. */
export function PlacesComments({ posts, places, onShow, marked, onMark }: PlacesCommentsProps) {
  const { t, fmt } = useI18n()
  const text = t.pagePlaces
  if (posts.length === 0) return <p className="muted page-empty">{text.none}</p>
  return (
    <ol className="page-comments">
      {posts.map((post) => {
        const current = places?.find((place) => place.id === post.place.id)
        const heading = current?.heading ?? post.place.heading
        return (
          <li key={post.key} id={`page-comment-${post.number}`} className={`page-comment${post.isMine ? ' is-mine' : ''}${marked === post.key ? ' is-marked' : ''}`} onPointerEnter={() => onMark(post.key)} onPointerLeave={() => onMark(undefined)}>
            <span className="page-comment-top">
              <span className="page-pin-number">
                {post.number}
              </span>
              <b>{printable(heading)}</b>
              <span className="muted">
                {post.who} · {fmt.relative(post.at, t.time.justNow)}
              </span>
            </span>
            {post.body === '' ? null : <span className="inbox-post-text">{post.body}</span>}
            {current === undefined ? (
              <span className="muted small">{text.notInPage}</span>
            ) : onShow === undefined ? null : (
              <button type="button" className="page-comment-show" onClick={() => onShow(post.place.id)}>
                {text.show}
              </button>
            )}
          </li>
        )
      })}
    </ol>
  )
}
