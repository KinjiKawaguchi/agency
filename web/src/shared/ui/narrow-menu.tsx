import { useId, useState, type CSSProperties, type MouseEvent, type ReactNode } from 'react'
import { IconButton } from '@/icons/IconButton'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useOnDemand, type OnDemand } from '@/shared/lib/loading'
import { PlainPopover } from '@/shared/ui/plain-popover'
import './narrow-menu.css'

/** How wide the menu is, how far it stands from its button, and from the edges of the window, in px. */
const WIDTH = 320
const GAP = 8
const EDGE = 8
/** The most a menu takes of the height of the window: a longer one scrolls inside. */
const HEIGHT = 440

/** Where the menu stands in the window: under its button, their right edges in line, and never past an edge. */
export function placeUnder(button: { right: number; bottom: number }, windowWidth: number): CSSProperties {
  const width = Math.min(WIDTH, windowWidth - 2 * EDGE)
  const left = Math.max(EDGE, Math.min(button.right - width, windowWidth - width - EDGE))
  const top = button.bottom + GAP
  return { inset: `${top}px auto auto ${left}px`, maxHeight: `min(${HEIGHT}px, calc(100dvh - ${top + EDGE}px))` }
}

const Waiting = () => (
  <Loading>
    <Skeleton />
    <Skeleton />
    <Skeleton kind="short" />
  </Loading>
)

interface NarrowMenuProps<Part> {
  icon: 'filter' | 'sort'
  /** The word of the button; what is in force is in it too, as the dot that marks it is not read. */
  label: string
  /** Something is in force that is not as given. */
  isOn: boolean
  /** What the menu shows: its files are asked for once the button is pointed at, focused or pressed. */
  part: OnDemand<Part>
  children: (part: Part) => ReactNode
  /** What stands in the menu where its files did not come, with the way to ask again. */
  failed: (failures: number, onTryAgain: () => void) => ReactNode
}

/** A button at the end of a list's heading, and the menu it opens. */
export function NarrowMenu<Part>({ icon, label, isOn, part, children, failed }: NarrowMenuProps<Part>) {
  const id = useId()
  const { part: shown, failures, ask, warm } = useOnDemand(part)
  const [place, setPlace] = useState<CSSProperties>()
  // Each opening starts anew: the words typed in the menu the last time are gone.
  // stand-in-ok(index): how often the menu was closed, a count of the page itself
  const [closings, setClosings] = useState(0)
  const press = (event: MouseEvent<HTMLButtonElement>) => {
    setPlace(placeUnder(event.currentTarget.getBoundingClientRect(), document.documentElement.clientWidth))
    ask()
  }
  return (
    <>
      <IconButton
        icon={icon}
        label={label}
        className={isOn ? 'narrow-button is-on' : 'narrow-button'}
        aria-haspopup="dialog"
        popoverTarget={id}
        onPointerEnter={warm}
        onFocus={warm}
        onClick={press}
      />
      <PlainPopover
        id={id}
        className="narrow-menu"
        style={place}
        aria-label={label}
        onToggle={(event) => {
          if (event.newState === 'closed') setClosings((now) => now + 1)
        }}
      >
        {place === undefined ? null : <div key={closings}>{shown !== undefined ? children(shown) : failures > 0 ? failed(failures, ask) : <Waiting />}</div>}
      </PlainPopover>
    </>
  )
}
