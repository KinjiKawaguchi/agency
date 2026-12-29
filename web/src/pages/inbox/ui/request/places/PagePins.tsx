import '@/i18n/areas/pagePlaces'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import type { PlaceBox } from '@/entities/explanation'
import type { PlacedPost } from './PlacesComments'

interface PagePinsProps {
  posts: readonly PlacedPost[]
  boxes: readonly PlaceBox[]
  /** The comment pointed at, in the drawer or by its pin: its pin is drawn larger. */
  marked: string | undefined
  onMark: (key: string | undefined) => void
  /** A pin pressed: its comment opens in the drawer. */
  onOpen: (key: string) => void
}

/** The size of a pin, how far apart the pins of one place stand, and how far a pin stands in from the right edge of its place (so that it stays within the place, and the frame) and above its top. */
const PIN = 26
const STEP = 24
const IN_FROM_RIGHT = PIN + 2
const ABOVE = 12

/**
 * The comments' pins over a request's page: each comment about a place is a numbered pin at the top right of its place, where the relay says the place is. The pins are the app's own buttons, in a
 * layer of the app over the frame and clipped to it: the page can move where its places are said to be, but never draws, hides or presses a pin.
 */
export function PagePins({ posts, boxes, marked, onMark, onOpen }: PagePinsProps) {
  const { t } = useI18n()
  const seen = new Map<string, number>()
  const pins = posts.flatMap((post) => {
    const box = boxes.find((one) => one.id === post.place.id)
    if (box === undefined) return []
    const nth = seen.get(post.place.id) ?? 0 /* stand-in-ok(index): the first pin of a place has none before it */
    seen.set(post.place.id, nth + 1)
    return [{ post, left: Math.max(4, box.left + box.width - IN_FROM_RIGHT - nth * STEP), top: Math.max(2, box.top - ABOVE) }]
  })
  if (pins.length === 0) return null
  return (
    <div className="page-pins">
      {pins.map(({ post, left, top }) => (
        <PlainButton
          key={post.key}
          look="bare"
          className={`page-pin${post.isMine ? ' is-mine' : ''}${marked === post.key ? ' is-marked' : ''}`}
          style={{ left: Math.round(left), top: Math.round(top), width: PIN, height: PIN }}
          aria-label={t.pagePlaces.pin(post.number, printable(post.place.heading))}
          title={t.pagePlaces.pin(post.number, printable(post.place.heading))}
          onPointerEnter={() => onMark(post.key)}
          onPointerLeave={() => onMark(undefined)}
          onClick={() => onOpen(post.key)}
        >
          {post.number}
        </PlainButton>
      ))}
    </div>
  )
}
