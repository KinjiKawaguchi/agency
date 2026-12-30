import { Fragment, useEffect, useId, useLayoutEffect, useRef, useState, type PointerEvent, type ReactNode } from 'react'
import { flushSync } from 'react-dom'
import { useI18n } from '@/i18n'
import { onDemand, useOnDemand } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import { PartNotLoaded } from '../PartNotLoaded'
import '@/shared/ui/theme.css'
import './place.css'
import '@/i18n/areas/orgUnits'

/** How long the pointer rests on the line before the place opens, and how long it may be away before it closes, in ms. */
const REST = 200
const AWAY = 180
/** How far the place stands from the line, and from the edges of the window, in px. */
const GAP = 6
const EDGE = 8

/** The levels are not in view with the line, so their files come once it is pointed at, focused or pressed. */
const placeLevels = onDemand(() => import('./PlaceLevels').then((module) => module.PlaceLevels))

export interface PlaceLineProps {
  /** The name of the org, where every way begins. */
  org: string
  /** The names of the units above, from the top one down. */
  way: readonly string[]
  /** What the page is of: a unit, a person or a seat. */
  name: string
  /** A direct way to the seat's unit, in place of the last unit's name. */
  unitLink?: ReactNode
}

/** Puts the place under its line, or over it where there is no room below, and never past an edge of the window. */
function stand(box: HTMLElement, line: DOMRect): void {
  const below = line.bottom + GAP
  const above = line.top - GAP - box.offsetHeight
  const isOver = below + box.offsetHeight + EDGE > window.innerHeight && above >= EDGE
  box.style.left = `${Math.max(EDGE, Math.min(line.left, document.documentElement.clientWidth - box.offsetWidth - EDGE))}px`
  box.style.top = `${isOver ? above : below}px`
}

const WaitingLevels = ({ count }: { count: number }) => (
  <Loading>
    {Array.from({ length: count }, (_, level) => (
      <Skeleton key={level} kind="short" />
    ))}
  </Loading>
)

/**
 * Where a unit, a person or a seat is, on one line: the units above it. Resting on the line or pressing it shows the place in the org, level by level. The browser itself closes it at Escape
 * and at a press outside. Nothing for what stands at the top.
 */
export function PlaceLine({ org, way, name, unitLink }: PlaceLineProps) {
  const { t } = useI18n()
  const id = useId()
  const line = useRef<HTMLButtonElement>(null)
  const box = useRef<HTMLDivElement>(null)
  const timer = useRef<number>(undefined)
  // One that a press opened stays when the pointer leaves.
  const isKept = useRef(false)
  const [isOpen, setOpen] = useState(false)
  const { part: Levels, failures, ask, warm } = useOnDemand(placeLevels)
  // The place is drawn when it is first asked for, and before it is shown: where it stands depends on its size.
  const [isDrawn, setDrawn] = useState(false)
  useEffect(() => () => window.clearTimeout(timer.current), [])
  // What comes into an open one gives it another size.
  useLayoutEffect(() => {
    if (isOpen && line.current !== null && box.current !== null) stand(box.current, line.current.getBoundingClientRect())
  }, [isOpen, Levels, failures])
  if (way.length === 0) return null

  const show = (): void => {
    if (line.current === null || box.current === null) return
    flushSync(() => {
      ask()
      setDrawn(true)
    })
    box.current.showPopover()
    stand(box.current, line.current.getBoundingClientRect())
  }
  const later = (wait: number, act: () => void) => (event: PointerEvent) => {
    if (event.pointerType !== 'mouse') return
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(act, wait)
  }
  const enter = later(REST, () => {
    if (!isOpen) show()
  })
  const leave = later(AWAY, () => {
    if (!isKept.current && isOpen) box.current?.hidePopover()
  })
  const press = (): void => {
    window.clearTimeout(timer.current)
    if (isOpen && isKept.current) return box.current?.hidePopover()
    isKept.current = true
    if (!isOpen) show()
  }
  const above = way.slice(0, -1)
  return (
    <>
      <PlainButton
        ref={line}
        look="bare"
        className="place-line"
        aria-label={t.orgUnits.place.show(way.join(' › '))}
        aria-expanded={isOpen}
        aria-controls={id}
        // The browser closes an open one at a press outside, and the line is outside: told that the line is its own, it leaves the press to the line.
        popoverTarget={id}
        onClick={(event) => {
          event.preventDefault()
          press()
        }}
        onFocus={warm}
        onPointerEnter={(event) => {
          warm()
          enter(event)
        }}
        onPointerLeave={leave}
      >
        {above.length === 0 ? null : (
          <span className="place-above">
            {above.map((name, depth) => (
              <Fragment key={depth}>
                {depth === 0 ? null : <span className="place-mark">›</span>}
                <span className="place-name">{name}</span>
              </Fragment>
            ))}
          </span>
        )}
        {above.length === 0 ? null : <span className="place-mark">›</span>}
        <span className="place-end">{way.at(-1)}</span>
      </PlainButton>
      <div
        ref={box}
        id={id}
        popover="auto"
        role="dialog"
        className="place-card"
        aria-label={t.orgUnits.place.title(name)}
        onToggle={(event) => {
          setOpen(event.newState === 'open')
          if (event.newState !== 'open') isKept.current = false
        }}
        onPointerEnter={enter}
        onPointerLeave={leave}
      >
        {!isDrawn ? null : Levels !== undefined ? <Levels org={org} way={way} name={name} unitLink={unitLink} /> : failures > 0 ? <PartNotLoaded failures={failures} onTryAgain={ask} /> : <WaitingLevels count={way.length + 2} />}
      </div>
    </>
  )
}
