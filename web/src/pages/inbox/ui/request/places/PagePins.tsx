import '@/i18n/areas/pagePlaces'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import type { PlaceBox } from '@/entities/explanation'
import type { PlacedPost } from './posts'

interface PagePinsProps {
  posts: readonly PlacedPost[]
  boxes: readonly PlaceBox[]
  /** The comment pointed at, in the drawer or by its pin: its pin is drawn larger. */
  marked: string | undefined
  onMark: (key: string | undefined) => void
  /** A pin pressed opens the drawer at the section's first comment. */
  onOpen: (key: string, place: string) => void
}

/** The size of a pin and its inset from the right and top of its section. */
const PIN = 26
const IN_FROM_RIGHT = PIN + 2
const ABOVE = 12

/**
 * One pin per section with comments, showing their count. The app draws the buttons over the frame using the section boxes from the relay.
 */
export function PagePins({ posts, boxes, marked, onMark, onOpen }: PagePinsProps) {
  const { t } = useI18n()
  const pins = boxes.flatMap((box) => {
    const comments = posts.filter((post) => post.place.id === box.id)
    const [first] = comments
    return first === undefined ? [] : [{ box, first, comments }]
  })
  if (pins.length === 0) return null
  return (
    <div className="page-pins">
      {pins.map(({ box, first, comments }) => {
        const label = t.pagePlaces.pin(comments.length, printable(first.place.heading))
        const left = Math.max(4, box.left + box.width - IN_FROM_RIGHT)
        const top = Math.max(2, box.top - ABOVE)
        return (
          <PlainButton
            key={box.id}
            look="bare"
            className={`page-pin${comments.some((post) => post.isMine) ? ' is-mine' : ''}${comments.some((post) => post.key === marked) ? ' is-marked' : ''}`}
            style={{ left, top, width: PIN, height: PIN }}
            aria-label={label}
            title={label}
            onPointerEnter={() => onMark(first.key)}
            onPointerLeave={() => onMark(undefined)}
            onClick={() => onOpen(first.key, box.id)}
          >
            {comments.length}
          </PlainButton>
        )
      })}
    </div>
  )
}
