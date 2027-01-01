import * as React from "react"
import { cn } from "./plain-cn"
import { Icon } from "@/icons/Icon"

/** How long the pointer rests on the mark before it opens, and how long it may be away before it closes, in ms. */
const REST = 200
const AWAY = 150
/** How far it stands from the mark, and from the edges of the window, in px. */
const GAP = 6
const EDGE = 8

/** Where it stands in the window, with room above taking precedence when the caller asks for it. */
function placeOf(mark: DOMRect, width: number, height: number, page: { width: number; height: number }, preferAbove = false): { left: number; top: number } {
  const left = Math.max(EDGE, Math.min(mark.left, page.width - width - EDGE))
  const below = mark.bottom + GAP
  const above = mark.top - GAP - height
  return { left, top: above >= EDGE && (preferAbove || below + height + EDGE > page.height) ? above : below }
}

/**
 * An ⓘ beside a name: resting on it or pressing it shows what the name means. The browser itself closes it at Escape and at a press outside (`popover="auto"`).
 * One that a press opened stays when the pointer leaves.
 */
function Info({
  label,
  isWide = false,
  isTrouble = false,
  ellipsis = false,
  preferAbove = false,
  isList = false,
  said,
  children,
}: {
  /** What the mark is called: "About the confirmation". */
  label: string
  /** Room for a picture, where a few lines of words would not need it. */
  isWide?: boolean
  /** It stands at the end of a line that says what went wrong, and has that line's colour. */
  isTrouble?: boolean
  /** The words it opens are cut from the line at this point. */
  ellipsis?: boolean
  preferAbove?: boolean
  /** What it opens is a list with a height and edges of its own, which scrolls in it. */
  isList?: boolean
  /** Words that are part of the mark: it stands before them, mark and words are one button, and they are its name. `label` then names only what it opens. */
  said?: string
  children: React.ReactNode
}) {
  const id = React.useId()
  const mark = React.useRef<HTMLButtonElement>(null)
  const box = React.useRef<HTMLSpanElement>(null)
  const timer = React.useRef<number>(undefined)
  const isKept = React.useRef(false)
  const [isOpen, setOpen] = React.useState(false)
  React.useEffect(() => () => window.clearTimeout(timer.current), [])

  const show = () => {
    if (mark.current === null || box.current === null) return
    const opened = box.current
    opened.showPopover()
    // A stable scrollbar gutter reserves space even when the root's clientWidth includes it.
    const width = document.documentElement.getBoundingClientRect().width
    const { left, top } = placeOf(mark.current.getBoundingClientRect(), opened.offsetWidth, opened.offsetHeight, { width, height: window.innerHeight }, preferAbove)
    opened.style.left = `${left}px`
    opened.style.top = `${top}px`
  }
  const later = (wait: number, act: () => void) => (event: React.PointerEvent) => {
    if (event.pointerType !== "mouse") return
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(act, wait)
  }
  const enter = later(REST, () => {
    if (!isOpen) show()
  })
  const leave = later(AWAY, () => {
    if (!isKept.current) box.current?.hidePopover()
  })
  const press = () => {
    window.clearTimeout(timer.current)
    if (isOpen && isKept.current) return box.current?.hidePopover()
    isKept.current = true
    if (!isOpen) show()
  }

  return (
    <>
      <button
        ref={mark}
        type="button"
        data-slot="info"
        aria-label={said === undefined ? label : undefined}
        aria-expanded={isOpen}
        aria-controls={id}
        // The browser closes an open one at a press outside, and the mark is outside: told that the mark is its own, it leaves the press to the mark.
        popoverTarget={id}
        onClick={(event) => {
          event.preventDefault()
          press()
        }}
        onPointerEnter={enter}
        onPointerLeave={leave}
        className={cn(
          "relative z-1 rounded-full transition-colors after:absolute hover:bg-muted aria-expanded:bg-muted [&_svg]:size-4.25",
          said === undefined
            ? "-mx-1 -my-0.5 grid size-6 place-items-center after:-inset-2.5"
            : "-mx-2 inline-flex min-w-0 items-center gap-1.5 rounded-[14px] px-2 py-1 text-left font-semibold after:-inset-y-1.5 after:inset-x-0 [&_svg]:shrink-0",
          isTrouble
            ? "text-(--destructive-text)"
            : "text-(--ink-3) hover:text-foreground aria-expanded:text-foreground"
        )}
      >
        {ellipsis ? <span aria-hidden="true">…</span> : <Icon name="info" />}
        {said === undefined ? null : <span>{said}</span>}
      </button>
      <span
        ref={box}
        id={id}
        popover="auto"
        role="dialog"
        aria-label={label}
        data-slot="info-content"
        onToggle={(event) => {
          setOpen(event.newState === "open")
          if (event.newState !== "open") isKept.current = false
        }}
        onPointerEnter={enter}
        onPointerLeave={leave}
        className={cn(
          "fixed inset-auto m-0 box-border scale-95 rounded-xl bg-(--bg) p-3 text-(length:--text-support) leading-[1.7] font-normal text-foreground opacity-0 shadow-(--shadow-float) ring-1 ring-border transition-[scale,opacity,display,overlay] transition-discrete duration-(--time-change) ease-(--ease-move) motion-reduce:transition-none open:scale-100 open:opacity-100 starting:open:scale-95 starting:open:opacity-0",
          isList ? "notice-card" : undefined,
          isWide ? "w-max max-w-[min(460px,calc(100%-16px))]" : "w-[min(300px,calc(100%-16px))]"
        )}
      >
        {children}
      </span>
    </>
  )
}

export { Info, placeOf }
