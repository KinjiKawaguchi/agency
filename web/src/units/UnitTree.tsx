import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from 'react'
import type { OrgChart } from '../api/clientApi'
import { useI18n } from '../i18n'
import { useFolding } from '../orgchart/foldState'
import { PAGE, firstVisible, rowsOf, shiftOf, stackOf, treeOf } from './unitModel'
import './units.css'
import '../i18n/areas/orgUnits'

/** How far each level steps to the right, in pixels; the same as `--ind` of units.css. */
const INDENT = 16
/** From this level on, a row says its level, since the steps no longer say it (the tree slides left as it is read). */
const SAYS_LEVEL_FROM = 4

interface Props {
  org: string
  chart: OrgChart
  /** The unit that is open, if any. */
  selected: string | undefined
  onSelect: (unit: string) => void
}

/**
 * The tree of an org's units, whole and as deep as the org is. Each level steps right by the same width; as the list scrolls into a deep branch the
 * tree slides left with it, so that the row being read stays near the left edge, and the units above it that slid out of sight stay on top, a few
 * of them, with a count of the levels they hide. Many children of one unit come a page at a time.
 */
export function UnitTree({ org, chart, selected, onSelect }: Props) {
  const { t } = useI18n()
  const text = t.orgUnits
  const tree = useMemo(() => treeOf(chart), [chart])
  const ids = useMemo(() => chart.units.map((unit) => unit.id), [chart])
  const { folded, toggle } = useFolding(org, ids)
  const [limits, setLimits] = useState<Readonly<Record<string, number>>>({})
  const rows = useMemo(() => rowsOf(tree, folded, limits), [tree, folded, limits])
  const scroller = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLDivElement>(null)
  const stackBox = useRef<HTMLDivElement>(null)
  // The unit whose ancestors are stacked on top: the one at the top of the list.
  const [reading, setReading] = useState<string | undefined>(undefined)

  const update = useCallback(() => {
    const view = scroller.current
    const slider = canvas.current
    if (view === null || slider === null) return
    const edge = view.getBoundingClientRect().top + (stackBox.current?.offsetHeight ?? 0) + 2
    const nodes = Array.from(slider.querySelectorAll<HTMLElement>('[data-row]'))
    const index = firstVisible(nodes.map((node) => node.getBoundingClientRect().bottom), edge)
    const first = index === undefined ? undefined : nodes[index]
    if (first === undefined) return
    slider.style.setProperty('--shift', `${shiftOf(Number(first.dataset.depth), INDENT)}px`)
    setReading(first.dataset.unit)
  }, [])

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
  }, [update, rows])

  const { hidden, shown, hiddenUpTo } = stackOf(reading === undefined ? [] : tree.pathOf(reading).slice(0, -1))
  const scrollTo = (id: string): void => canvas.current?.querySelector(`[data-unit="${CSS.escape(id)}"]`)?.scrollIntoView?.({ block: 'start' })
  return (
    <div className="unit-tree" ref={scroller}>
      <div className="unit-stack" ref={stackBox} aria-label={text.above}>
        {hiddenUpTo === undefined ? null : (
          <button type="button" className="unit-anc more" onClick={() => scrollTo(hiddenUpTo.id)}>
            {text.moreAbove(hidden)}
          </button>
        )}
        {shown.map((unit, index) => (
          <button key={unit.id} type="button" className="unit-anc" style={{ paddingLeft: index * 10 }} onClick={() => scrollTo(unit.id)}>
            {index === 0 ? '' : '└ '}
            {unit.label}
          </button>
        ))}
      </div>
      <div className="unit-canvas" ref={canvas} role="group" aria-label={text.treeLabel}>
        {rows.map((row) => {
          const style = { '--d': row.depth } as CSSProperties
          if (row.kind === 'more') {
            return (
              <div key={`more-${row.parent}`} className="unit-row" style={style} data-row="" data-depth={row.depth} data-unit={row.parent}>
                <span className="unit-fold" />
                <button type="button" className="btn quiet" onClick={() => setLimits((now) => ({ ...now, [row.parent]: (now[row.parent] ?? PAGE) + PAGE }))}>
                  {text.showMore(Math.min(PAGE, row.rest), row.rest)}
                </button>
              </div>
            )
          }
          const unit = tree.units.get(row.id)
          if (unit === undefined) return null
          return (
            <div key={row.id} className="unit-row" style={style} data-row="" data-depth={row.depth} data-unit={row.id}>
              {row.hasChildren ? (
                <button type="button" className="unit-fold" aria-expanded={row.isOpen} aria-label={row.isOpen ? text.fold(unit.label) : text.unfold(unit.label)} onClick={() => toggle(row.id)}>
                  {row.isOpen ? '▾' : '▸'}
                </button>
              ) : (
                <span className="unit-fold" />
              )}
              <button type="button" className="unit-node" aria-current={selected === row.id ? 'true' : undefined} title={unit.label} onClick={() => onSelect(row.id)}>
                <span className="unit-name">{unit.label}</span>
                {row.depth >= SAYS_LEVEL_FROM ? <span className="unit-level">{text.level(row.depth + 1)}</span> : null}
              </button>
            </div>
          )
        })}
      </div>
    </div>
  )
}
