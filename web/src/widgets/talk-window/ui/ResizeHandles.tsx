import { useRef, type KeyboardEvent, type PointerEvent } from 'react'
import { useI18n } from '@/i18n'
import { KEY_STEP, LEAST_HEIGHT, LEAST_WIDTH, MOST_WIDTH, mostHeight, resizedFrom, type Edges, type Placed, type Viewport } from '../model/windowPlace'
import '@/i18n/areas/talkWindow'

/** The handles on the window's sides and corners, by the edges each one moves. */
const HANDLES: ReadonlyArray<{ name: string; edges: Edges }> = [
  { name: 'n', edges: { left: false, right: false, top: true, bottom: false } },
  { name: 's', edges: { left: false, right: false, top: false, bottom: true } },
  { name: 'w', edges: { left: true, right: false, top: false, bottom: false } },
  { name: 'e', edges: { left: false, right: true, top: false, bottom: false } },
  { name: 'nw', edges: { left: true, right: false, top: true, bottom: false } },
  { name: 'ne', edges: { left: false, right: true, top: true, bottom: false } },
  { name: 'sw', edges: { left: true, right: false, top: false, bottom: true } },
  { name: 'se', edges: { left: false, right: true, top: false, bottom: true } },
]

/** What an arrow key does on the edge that has the keyboard: the left side is moved left and right, the top up and down, as the pointer would move them. */
const KEYS: Readonly<Record<string, { name: string; dx: number; dy: number }>> = {
  ArrowLeft: { name: 'w', dx: -KEY_STEP, dy: 0 },
  ArrowRight: { name: 'w', dx: KEY_STEP, dy: 0 },
  ArrowUp: { name: 'n', dx: 0, dy: -KEY_STEP },
  ArrowDown: { name: 'n', dx: 0, dy: KEY_STEP },
}

interface HandlesProps {
  /** Where the window is drawn, and how big. */
  at: Placed
  viewport: Viewport
  reserved: number
  /** The window as it is while an edge is held; none once it is let go. */
  onLive: (live: Placed | null) => void
  /** The window as it was let go, or as a key left it. */
  onResized: (made: Placed) => void
}

interface Start {
  x: number
  y: number
  edges: Edges
  origin: Placed
}

/**
 * The edges and corners of a floating window, which make it bigger or smaller when they are dragged (`resizedFrom`). The left side and the top also take the keyboard: they are separators
 * that say the width and the height, and the arrow keys move them. The other handles are for the pointer alone, so that the keyboard goes through two stops and not eight.
 */
export function ResizeHandles({ at, viewport, reserved, onLive, onResized }: HandlesProps) {
  const { t } = useI18n()
  const start = useRef<Start | null>(null)
  const follow = (event: PointerEvent<HTMLElement>): Placed | null => {
    const begun = start.current
    return begun === null ? null : resizedFrom(begun.origin, begun.edges, event.clientX - begun.x, event.clientY - begun.y, viewport, reserved)
  }
  const onKeyDown = (name: string) => (event: KeyboardEvent<HTMLElement>) => {
    const step = KEYS[event.key]
    if (step === undefined || step.name !== name) return
    event.preventDefault()
    const edges = HANDLES.find((handle) => handle.name === name)?.edges
    if (edges !== undefined) onResized(resizedFrom(at, edges, step.dx, step.dy, viewport, reserved))
  }
  return (
    <>
      {HANDLES.map(({ name, edges }) => {
        const takesKeys = name === 'w' || name === 'n'
        const keyProps = takesKeys
          ? {
              role: 'separator',
              tabIndex: 0,
              'aria-label': t.talkWindow.name,
              'aria-orientation': name === 'w' ? ('vertical' as const) : ('horizontal' as const),
              'aria-valuenow': Math.round(name === 'w' ? at.width : at.height),
              'aria-valuemin': name === 'w' ? LEAST_WIDTH : Math.min(LEAST_HEIGHT, at.height),
              'aria-valuemax': name === 'w' ? MOST_WIDTH : Math.round(Math.max(at.height, mostHeight(viewport, reserved))),
              onKeyDown: onKeyDown(name),
            }
          : { 'aria-hidden': true }
        return (
          <div
            key={name}
            className={`tw-resize tw-resize-${name}`}
            {...keyProps}
            onPointerDown={(event) => {
              if (event.button !== 0) return
              event.preventDefault()
              event.currentTarget.setPointerCapture?.(event.pointerId)
              start.current = { x: event.clientX, y: event.clientY, edges, origin: at }
              onLive(at)
            }}
            onPointerMove={(event) => {
              const next = follow(event)
              if (next !== null) onLive(next)
            }}
            onPointerUp={(event) => {
              const next = follow(event)
              start.current = null
              onLive(null)
              if (next !== null) onResized(next)
            }}
            onPointerCancel={() => {
              start.current = null
              onLive(null)
            }}
          />
        )
      })}
    </>
  )
}
