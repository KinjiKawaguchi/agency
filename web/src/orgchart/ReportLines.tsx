import { useLayoutEffect, useState } from 'react'
import type { Link } from './areas'

const PHONE = '(max-width: 720px)'

/** A phone draws the chart as an indented list, where the words "reports to" on each card carry the meaning and no line is drawn. */
const isPhone = (): boolean => typeof window.matchMedia === 'function' && window.matchMedia(PHONE).matches

interface Place {
  x: number
  y: number
  width: number
  height: number
}

/** Where an element is inside the chart, in the chart's own pixels: the layout offsets, so that a zoom (a transform) does not move it. */
function placeOf(element: HTMLElement, root: HTMLElement): Place {
  let x = 0
  let y = 0
  for (let at: HTMLElement | null = element; at !== null && at !== root; at = at.offsetParent instanceof HTMLElement ? at.offsetParent : null) {
    x += at.offsetLeft
    y += at.offsetTop
  }
  return { x, y, width: element.offsetWidth, height: element.offsetHeight }
}

/** How far under a manager's box the lines to it run sideways, so that those of one manager share one bar. */
const BAR = 14

/** The line from a box to the box it reports to: up from the top of the one, along a bar under the other, and up to its bottom; or straight across between boxes that stand side by side. */
function elbow(from: Place, to: Place): string {
  const startX = from.x + from.width / 2
  const endX = to.x + to.width / 2
  const bottom = to.y + to.height
  const bar = bottom + BAR
  if (from.y >= bar) return `M${startX} ${from.y} V${bar} H${endX} V${bottom}`
  const level = to.y + to.height / 2
  return from.x < to.x ? `M${from.x + from.width} ${level} H${to.x}` : `M${from.x} ${level} H${to.x + to.width}`
}

interface Props {
  /** The chart the lines are drawn over, once it is on the page. */
  root: HTMLElement | null
  links: readonly Link[]
  /** The element a card's end of a line is on: the card, or the header of the folded unit that hides it. */
  anchorOf: (cardKey: string) => string
}

/** The lines "reports to", drawn over the chart from where its boxes are, again when the chart changes size or a unit folds. */
export function ReportLines({ root, links, anchorOf }: Props) {
  const [drawn, setDrawn] = useState<{ width: number; height: number; paths: string[] }>({ width: 0, height: 0, paths: [] })
  useLayoutEffect(() => {
    const chart = root
    if (chart === null) return undefined
    const draw = (): void => {
      if (isPhone()) {
        setDrawn((before) => (before.paths.length === 0 ? before : { width: 0, height: 0, paths: [] }))
        return
      }
      const anchors = new Map<string, HTMLElement>()
      for (const element of chart.querySelectorAll<HTMLElement>('[data-anchor]')) if (element.dataset.anchor !== undefined) anchors.set(element.dataset.anchor, element)
      const seen = new Set<string>()
      const paths: string[] = []
      for (const link of links) {
        const startAnchor = anchorOf(link.reporter)
        const endAnchor = anchorOf(link.manager)
        const pair = `${startAnchor}|${endAnchor}`
        if (startAnchor === endAnchor || seen.has(pair)) continue
        seen.add(pair)
        const start = anchors.get(startAnchor)
        const end = anchors.get(endAnchor)
        if (start !== undefined && end !== undefined) paths.push(elbow(placeOf(start, chart), placeOf(end, chart)))
      }
      setDrawn({ width: chart.offsetWidth, height: chart.offsetHeight, paths })
    }
    draw()
    if (typeof ResizeObserver === 'undefined') return undefined
    const observer = new ResizeObserver(draw)
    observer.observe(chart)
    return () => observer.disconnect()
  }, [root, links, anchorOf])
  return (
    <svg className="pc-lines" aria-hidden="true" width={drawn.width} height={drawn.height}>
      {drawn.paths.map((path, index) => (
        <path key={index} d={path} />
      ))}
    </svg>
  )
}
