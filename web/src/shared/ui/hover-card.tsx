import * as React from "react"
import type { OnDemand } from "../lib/loading"
import { cn } from "./plain-cn"

/** How long the pointer rests on the name before the card opens, and how long it may be away before it closes, in ms. */
const REST = 350
const AWAY = 180

/** `asked` while the files of the card are on their way, `failed` when they did not come after a press, `going` while a closed one is still seen to go. */
type Stage = "gone" | "asked" | "failed" | "open" | "going"

/** What an open card needs of the name it stands beside (hover-card-content.tsx). */
export interface HoverCardStand {
  id: string
  name: React.RefObject<HTMLSpanElement | null>
  isPressed: boolean
  isOpen: boolean
  /** Whether a keyboard asked for it, which is then taken to it. */
  takesFocus: React.RefObject<boolean>
  /** Closes it, and is told when the browser has. */
  onClose: () => void
  /** It has been seen to go. */
  onGone: () => void
}

interface HoverCardProps<Card> {
  /** The files of the card. They come when the pointer or the keyboard first comes to a name, so that a page of names holds none of them. */
  card: OnDemand<Card>
  /** The card, a `HoverCardContent`, made only when it opens and gone once it has closed. */
  content: (card: Card, stand: HoverCardStand) => React.ReactNode
  /** What says that the files did not come after a press. After a rest alone nothing was asked for, and nothing is said. */
  failed: React.ReactNode
  /**
   * The name is a button of its own, which opens the card at a press too: the way of a phone and of a keyboard. Without it the name stands in something that a press opens, such as a
   * row, and the card opens for a resting pointer alone.
   */
  isPressed?: boolean
  /** The class of that button. */
  className?: string
  /** The name as it is drawn. */
  children: React.ReactNode
}

/**
 * A name beside which a card opens when the pointer rests on it. One that a press opened stays when the pointer leaves, and closes at Escape, at a press outside and at a second
 * press. One that only rested on opens closes with the pointer or at Escape. What it takes to draw and to place the card is in hover-card-content.tsx: here is only what notices
 * the pointer and the press, since names stand on every page.
 */
function HoverCard<Card>({ card, content, failed, isPressed = false, className, children }: HoverCardProps<Card>) {
  const id = React.useId()
  const name = React.useRef<HTMLSpanElement>(null)
  const timer = React.useRef<number>(undefined)
  const isKept = React.useRef(false)
  const takesFocus = React.useRef(false)
  const [stage, setStage] = React.useState<Stage>("gone")
  const isOpen = stage === "open"
  React.useEffect(
    () => () => {
      window.clearTimeout(timer.current)
      isKept.current = false
    },
    []
  )

  const close = React.useCallback(() => {
    window.clearTimeout(timer.current)
    isKept.current = false
    takesFocus.current = false
    setStage((now) => (now === "open" ? "going" : now === "asked" || now === "failed" ? "gone" : now))
  }, [])
  const gone = React.useCallback(() => setStage((now) => (now === "going" ? "gone" : now)), [])
  const near = () => void card.load().catch(() => undefined)
  const open = () => {
    if (card.now() !== undefined) return setStage("open")
    setStage("asked")
    // Only one that is still wanted opens: the pointer may have left, and a second press takes the first back.
    const settle = (next: Stage) => setStage((now) => (now === "asked" ? next : now))
    void card.load().then(
      () => settle("open"),
      () => {
        settle(isKept.current ? "failed" : "gone")
        isKept.current = false
        takesFocus.current = false
      }
    )
  }

  const later = (wait: number, act: () => void) => (event: React.PointerEvent) => {
    if (event.pointerType !== "mouse") return
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(act, wait)
  }
  const enter = later(REST, open)
  const leave = later(AWAY, () => {
    if (!isKept.current) close()
  })
  const press = (event: React.MouseEvent) => {
    event.preventDefault()
    window.clearTimeout(timer.current)
    if (isKept.current) return close()
    isKept.current = true
    // The card is at the end of the page: a keyboard is taken to it, and Escape takes it back to the name.
    takesFocus.current = event.detail === 0
    if (takesFocus.current) document.getElementById(id)?.focus()
    open()
  }

  const here = stage === "open" || stage === "going" ? card.now() : undefined
  return (
    // The card is a part of this for React, wherever it lies in the page: a pointer that goes from the name to the card has not left.
    <span
      ref={name}
      className="contents"
      onPointerEnter={(event) => {
        near()
        enter(event)
      }}
      onPointerLeave={leave}
      // What a press opens is the row's: the card goes, and does not come before the pointer has left and come back.
      onPointerDown={isPressed ? undefined : close}
    >
      {isPressed ? (
        <button
          type="button"
          data-slot="hover-card-trigger"
          className={cn("max-w-full min-w-0 rounded-md text-left text-inherit transition-[background-color,box-shadow] duration-(--time-touch) hover:bg-(--hover) hover:shadow-[0_0_0_6px_var(--hover)] aria-busy:cursor-progress aria-expanded:bg-(--hover) aria-expanded:shadow-[0_0_0_6px_var(--hover)]", className)}
          aria-haspopup="dialog"
          aria-expanded={isOpen}
          aria-busy={stage === "asked"}
          // The browser closes an open one at a press outside, and the name is outside: told that the name is its own, it leaves the press to the name.
          popoverTarget={id}
          onFocus={near}
          onClick={press}
        >
          {children}
        </button>
      ) : (
        children
      )}
      {stage === "failed" ? failed : null}
      {here === undefined ? null : content(here, { id, name, isPressed, isOpen, takesFocus, onClose: close, onGone: gone })}
    </span>
  )
}

export { HoverCard }
