import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import { INDENT, firstVisible, shiftOf, stackOf, type Row, type UnitTree } from '../../model/unitModel'

/** A "show more" row stands in its parent, and a person and a seat are under their unit, so the way of each includes that unit; a unit's own row stacks only what is above it. */
const isOnItsUnitsWay = (row: HTMLElement): boolean => row.dataset.more !== undefined || row.dataset.person !== undefined || row.dataset.seat !== undefined

/** A line of the stack: the 12px of units.css at its line height of 1.6, and the room under the last line. */
const STACK_LINE = 19.2
const STACK_BOTTOM = 5

/** The units above a row's that the tree draws: from the unit it shows alone, when it shows one, and from the top otherwise. */
function drawnAbove(tree: UnitTree, root: string | undefined, unit: string, isParent: boolean) {
  const path = tree.pathOf(unit).slice(0, isParent ? undefined : -1)
  const from = root === undefined ? 0 : path.findIndex((one) => one.id === root)
  return from < 0 ? [] : path.slice(from)
}

/** How tall the stack is when the row of `unit` is the first below it: a line for each ancestor shown and one for those that are hidden. */
function stackHeight(tree: UnitTree, root: string | undefined, unit: string, isParent: boolean): number {
  const { shown, hiddenUpTo } = stackOf(drawnAbove(tree, root, unit, isParent))
  const lines = shown.length + (hiddenUpTo === undefined ? 0 : 1)
  return lines === 0 ? 0 : lines * STACK_LINE + STACK_BOTTOM
}

/** Measure the visible rows after a change and at most once per scroll frame. */
function useScrollFrame(scroller: RefObject<HTMLDivElement | null>, rows: readonly Row[], update: () => void) {
  useEffect(() => {
    const view = scroller.current
    if (view === null) return
    let queued = 0
    const onScroll = (): void => {
      if (queued !== 0) return
      queued = requestAnimationFrame(() => {
        queued = 0
        update()
      })
    }
    view.addEventListener('scroll', onScroll, { passive: true })
    update()
    return () => {
      view.removeEventListener('scroll', onScroll)
      if (queued !== 0) cancelAnimationFrame(queued)
    }
  }, [update, rows, scroller])
}

/**
 * The reading of a deep tree: as the list scrolls into a branch the tree slides left, so that the row being read stays near the left edge, and the units above it
 * that slid out of sight stay on top, a few of them, with a count of the levels they hide. Where trees stand one under the other in the list (`isAmongOthers`), only the one
 * at the top of it does so. An organization that is folded (`isFolded`) has no row to read, though its rows keep their places under the fold.
 */
export function useStack(tree: UnitTree, root: string | undefined, rows: readonly Row[], scroller: RefObject<HTMLDivElement | null>, { isAmongOthers, isFolded }: { isAmongOthers: boolean; isFolded: boolean }) {
  const canvas = useRef<HTMLDivElement>(null)
  const stackBox = useRef<HTMLDivElement>(null)
  // The row at the top of the list: its unit, and whether the unit is the row's own way (a "show more" row stands in its parent, whose way includes it).
  const [reading, setReading] = useState<{ unit: string; isParent: boolean } | undefined>(undefined)

  const update = useCallback(() => {
    const view = scroller.current
    const slider = canvas.current
    if (view === null || slider === null) return
    const top = view.getBoundingClientRect().top
    // Among others a tree may stand further down, or have no more than the end of its last row left: then no units are over it.
    const rest = (): void => {
      slider.style.setProperty('--shift', '0px')
      setReading(undefined)
    }
    if (isFolded || (isAmongOthers && slider.getBoundingClientRect().top > top)) return rest()
    const nodes = Array.from(slider.querySelectorAll<HTMLElement>('[data-row]'))
    // stand-in-ok(routing): a row that names no unit (none does) stacks nothing; this reads the DOM of the tree, not a value of the node.
    const stackHeightOf = (node: HTMLElement): number => stackHeight(tree, root, node.dataset.unit ?? '', isOnItsUnitsWay(node))
    const index = firstVisible(
      nodes.length,
      (at) => (nodes[at] as HTMLElement).getBoundingClientRect().bottom - top,
      (at) => stackHeightOf(nodes[at] as HTMLElement) + 2,
    )
    const first = index === undefined ? undefined : nodes[index]
    if (first === undefined) return isAmongOthers ? rest() : undefined
    slider.style.setProperty('--shift', `${shiftOf(Number(first.dataset.depth), INDENT)}px`)
    // stand-in-ok(scale): the geometry of the stack that is drawn, a pixel height; the stack is empty before it is shown.
    view.style.setProperty('--stack', `${stackBox.current?.offsetHeight ?? 0}px`)
    // stand-in-ok(routing): the unit a row is of, read back from the tree's own rows, each of which names one.
    const unit = first.dataset.unit ?? ''
    const isParent = isOnItsUnitsWay(first)
    setReading((now) => (now?.unit === unit && now.isParent === isParent ? now : { unit, isParent }))
  }, [tree, root, scroller, isAmongOthers, isFolded])

  useScrollFrame(scroller, rows, update)

  // The target lands just below the stack it will have, which is of its own ancestors, not the one being shown now.
  const scrollTo = (id: string): void => {
    const view = scroller.current
    const target = canvas.current?.querySelector<HTMLElement>(`[data-unit="${CSS.escape(id)}"]`)
    if (view === null || target === null || target === undefined) return
    view.scrollTop += target.getBoundingClientRect().top - view.getBoundingClientRect().top - stackHeight(tree, root, id, isOnItsUnitsWay(target))
  }
  const above = stackOf(reading === undefined ? [] : drawnAbove(tree, root, reading.unit, reading.isParent))
  return { canvas, stackBox, scrollTo, ...above }
}
