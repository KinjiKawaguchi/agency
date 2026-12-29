import * as React from "react"
import { createPortal } from "react-dom"
import type { HoverCardStand } from "./hover-card"

/** How long a closed card stays in the page, so that its going is seen, in ms. */
const GOING = 300
/** How far it stands from the name, and from the edges of the window, in px. */
const GAP = 10
const EDGE = 8
/** Beside a wide row it stands past the row's words, and not past the whole row. */
const ROW_MOST = 280

type Side = "right" | "bottom"
interface Size {
  width: number
  height: number
}
interface Box extends Size {
  left: number
  top: number
}

const between = (least: number, value: number, most: number): number => Math.max(least, Math.min(value, most))

/**
 * Where the card stands in the window, and how high it may be: beside the name, on its left where there is no room on the right, and under it where there is none on either side
 * (over it where that has more room). It never covers the name, and never passes an edge.
 */
function cardPlaceOf(name: Box, card: Size, page: Size, side: Side): { left: number; top: number; most: number } {
  const right = name.left + name.width + GAP
  const left = name.left - GAP - card.width
  const isRight = right + card.width + EDGE <= page.width
  if (side === "right" && (isRight || left >= EDGE)) {
    const most = page.height - 2 * EDGE
    return { left: isRight ? right : left, top: between(EDGE, name.top, page.height - EDGE - Math.min(card.height, most)), most }
  }
  const start = between(EDGE, name.left, page.width - EDGE - card.width)
  const under = name.top + name.height + GAP
  const below = page.height - EDGE - under
  const above = name.top - GAP - EDGE
  if (card.height <= below || below >= above) return { left: start, top: under, most: below }
  return { left: start, top: name.top - GAP - Math.min(card.height, above), most: above }
}

interface HoverCardContentProps {
  /** What the name it stands beside gives it. */
  stand: HoverCardStand
  /** What the card is called: the name it stands beside. */
  label: string
  /** The side it opens on where there is room. */
  side?: Side
  children: React.ReactNode
}

const stop = (event: React.SyntheticEvent) => event.stopPropagation()

/**
 * The card beside a name (hover-card.tsx). It is the browser's own popover, so it lies over everything and needs no library. On a name that is no button it leaves what is open
 * elsewhere on the page alone; on one that is, it closes an open menu, as every popover of that kind does.
 */
function HoverCardContent({ stand: { id, name, isPressed, isOpen, takesFocus, onClose, onGone }, label, side = "right", children }: HoverCardContentProps) {
  const box = React.useRef<HTMLDivElement>(null)

  const place = React.useCallback(() => {
    const card = box.current
    // The name itself takes no room of its own (`contents`): the row it stands in does, or its button, or what a button in it is stretched over.
    const beside = name.current?.closest("[data-hover-card-name]") ?? (isPressed ? name.current?.firstElementChild : name.current?.closest("a, button"))
    if (card === null || beside == null) return
    const { left, top, width, height } = beside.getBoundingClientRect()
    const shown = { left, top, height, width: isPressed ? width : Math.min(width, ROW_MOST) }
    const at = cardPlaceOf(shown, { width: card.offsetWidth, height: card.scrollHeight }, { width: document.documentElement.clientWidth, height: window.innerHeight }, side)
    card.style.left = `${at.left}px`
    card.style.top = `${at.top}px`
    card.style.maxHeight = `${at.most}px`
  }, [name, isPressed, side])

  React.useLayoutEffect(() => {
    const card = box.current
    if (card === null) return
    if (!isOpen) {
      card.hidePopover()
      const going = window.setTimeout(onGone, GOING)
      return () => window.clearTimeout(going)
    }
    card.showPopover()
    place()
    // Only from the name, or from nowhere: the keyboard may have gone on to a field while the files were on their way.
    const from = document.activeElement
    if (takesFocus.current && (from === null || from === document.body || name.current?.contains(from) === true)) card.focus()
    // Heard on its way down, since the card keeps the keys that are pressed on it to itself. The key is taken: what lies under the card, such as a window that Escape closes too, stays.
    const leave = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing) return
      event.preventDefault()
      onClose()
    }
    // What is read comes into an open card and gives it another height, and the page may move under it.
    const seen = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(place)
    seen?.observe(card)
    window.addEventListener("scroll", place, true)
    window.addEventListener("resize", place)
    document.addEventListener("keydown", leave, true)
    return () => {
      seen?.disconnect()
      window.removeEventListener("scroll", place, true)
      window.removeEventListener("resize", place)
      document.removeEventListener("keydown", leave, true)
    }
  }, [isOpen, place, name, takesFocus, onClose, onGone])

  return createPortal(
    <div
      ref={box}
      id={id}
      popover={isPressed ? "auto" : "manual"}
      role="dialog"
      tabIndex={-1}
      aria-label={label}
      data-slot="hover-card-content"
      onToggle={(event) => {
        if (event.newState === "closed") onClose()
      }}
      // It lies in the row for React alone: a press on it is not one on the row.
      onClick={stop}
      onKeyDown={stop}
      onPointerDown={stop}
      className="fixed inset-auto m-0 box-border w-100 max-w-[calc(100vw-16px)] scale-95 overflow-y-auto [scrollbar-width:thin] rounded-xl bg-(--bg) p-4 text-sm font-normal text-foreground opacity-0 shadow-(--shadow-float) ring-1 ring-border transition-[scale,opacity,display,overlay] transition-discrete duration-(--time-change) ease-(--ease-move) outline-none motion-reduce:transition-none open:scale-100 open:opacity-100 starting:open:scale-95 starting:open:opacity-0"
    >
      {children}
    </div>,
    document.body
  )
}

export { HoverCardContent, cardPlaceOf }
