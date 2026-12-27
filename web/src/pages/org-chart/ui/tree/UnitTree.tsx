import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { useFolding } from './foldState'
import type { PersonState } from '@/api/teamview'
import { Face } from '@/people/Face'
import { TalkToOrgAgent } from '@/features/talk-to'
import { SeatCircle } from '../SeatCircle'
import type { AgentStates } from '../../model/useAgentStates'
import { TreeSearch } from './TreeSearch'
import { unitsAbove, type UnitHit } from './unitSearch'
import { INDENT, PAGE, firstVisible, rowsOf, shiftOf, stackOf, treeOf, type UnitTree as Tree } from '../../model/unitModel'
import '../units.css'
import '@/i18n/areas/orgUnits'
import '@/i18n/areas/talk'
import '@/i18n/areas/unitPlugins'

/** From this level on, a row says its level, since the steps no longer say it (the tree slides left as it is read). */
const SAYS_LEVEL_FROM = 4

/** A "show more" row stands in its parent, and a person and a seat are under their unit, so the way of each includes that unit; a unit's own row stacks only what is above it. */
const isOnItsUnitsWay = (row: HTMLElement): boolean => row.dataset.more !== undefined || row.dataset.person !== undefined || row.dataset.seat !== undefined

/** Whether a row is under `unit`; a row under no unit names '' there. */
const isUnder = (row: HTMLElement, unit: string | undefined): boolean => (unit === undefined ? row.dataset.unit === '' : row.dataset.unit === unit)

/**
 * What an agent is doing, as a dot: working is filled green, idle is a ring, not running is grey. A state the team did not give, or does not know, has no dot
 * (it is never drawn as idle), and while the teams are being read the dot is a placeholder.
 */
function AgentDot({ state, isLoading }: { state: PersonState | undefined; isLoading: boolean }) {
  const { t } = useI18n()
  if (state === undefined) return isLoading ? <span className="unit-dot is-loading" aria-hidden="true" /> : null
  if (state === 'unknown') return null
  return <span className={`unit-dot is-${state}`} role="img" aria-label={t.talk.states[state]} />
}

/** A line of the stack: the 12px of units.css at its line height of 1.6, and the room under the last line. */
const STACK_LINE = 19.2
const STACK_BOTTOM = 5

/** How tall the stack is when the row of `unit` is the first below it: a line for each ancestor shown and one for those that are hidden. */
function stackHeight(tree: Tree, unit: string, isParent: boolean): number {
  const { shown, hiddenUpTo } = stackOf(tree.pathOf(unit).slice(0, isParent ? undefined : -1))
  const lines = shown.length + (hiddenUpTo === undefined ? 0 : 1)
  return lines === 0 ? 0 : lines * STACK_LINE + STACK_BOTTOM
}

interface Props {
  org: string
  chart: OrgChart
  /** The unit that is open, if any. */
  selected: string | undefined
  onSelect: (unit: string) => void
  /** Opens the page of a person or an agent, from the unit it was shown under (none for one the org put in no unit). */
  onOpenPerson: (member: string, unit: string | undefined) => void
  /** The member whose page is open, if any. */
  openedPerson?: string | undefined
  /** What the teams say each agent is doing, as the node joined them to the agents of the org. */
  agentStates: AgentStates
  /** The units the node says a plugin's broken rule marks: the tree draws a mark for these and for no other. */
  marked?: ReadonlySet<string>
}

/**
 * The tree of an org's units, whole and as deep as the org is. Each level steps right by the same width; as the list scrolls into a deep branch the
 * tree slides left with it, so that the row being read stays near the left edge, and the units above it that slid out of sight stay on top, a few
 * of them, with a count of the levels they hide. Many children of one unit come a page at a time.
 */
export function UnitTree({ org, chart, selected, onSelect, onOpenPerson, openedPerson, agentStates, marked }: Props) {
  const { t } = useI18n()
  const text = t.orgUnits
  const tree = useMemo(() => treeOf(chart), [chart])
  const ids = useMemo(() => chart.units.map((unit) => unit.id), [chart])
  const { folded, toggle, unfold } = useFolding(org, ids)
  const [limits, setLimits] = useState<Readonly<Record<string, number>>>({})
  const rows = useMemo(() => rowsOf(tree, folded, limits), [tree, folded, limits])
  const scroller = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLDivElement>(null)
  const stackBox = useRef<HTMLDivElement>(null)
  // The row at the top of the list: its unit, and whether the unit is the row's own way (a "show more" row stands in its parent, whose way includes it).
  const [reading, setReading] = useState<{ unit: string; isParent: boolean } | undefined>(undefined)

  const update = useCallback(() => {
    const view = scroller.current
    const slider = canvas.current
    if (view === null || slider === null) return
    const top = view.getBoundingClientRect().top
    const nodes = Array.from(slider.querySelectorAll<HTMLElement>('[data-row]'))
    // stand-in-ok(routing): a row that names no unit (none does) stacks nothing; this reads the DOM of the tree, not a value of the node.
    const stackHeightOf = (node: HTMLElement): number => stackHeight(tree, node.dataset.unit ?? '', isOnItsUnitsWay(node))
    const index = firstVisible(
      nodes.length,
      (at) => (nodes[at] as HTMLElement).getBoundingClientRect().bottom - top,
      (at) => stackHeightOf(nodes[at] as HTMLElement) + 2,
    )
    const first = index === undefined ? undefined : nodes[index]
    if (first === undefined) return
    slider.style.setProperty('--shift', `${shiftOf(Number(first.dataset.depth), INDENT)}px`)
    // stand-in-ok(scale): the geometry of the stack that is drawn, a pixel height; the stack is empty before it is shown.
    view.style.setProperty('--stack', `${stackBox.current?.offsetHeight ?? 0}px`)
    // stand-in-ok(routing): the unit a row is of, read back from the tree's own rows, each of which names one.
    const unit = first.dataset.unit ?? ''
    const isParent = isOnItsUnitsWay(first)
    setReading((now) => (now?.unit === unit && now.isParent === isParent ? now : { unit, isParent }))
  }, [tree])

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

  const { hidden, shown, hiddenUpTo } = stackOf(reading === undefined ? [] : tree.pathOf(reading.unit).slice(0, reading.isParent ? undefined : -1))
  // The target lands just below the stack it will have, which is of its own ancestors, not the one being shown now.
  const scrollToRow = useCallback(
    (target: HTMLElement | null | undefined): void => {
      const view = scroller.current
      if (view === null || target === null || target === undefined) return
      // stand-in-ok(routing): a row that names no unit stacks nothing; this reads the DOM of the tree, not a value of the node.
      view.scrollTop += target.getBoundingClientRect().top - view.getBoundingClientRect().top - stackHeight(tree, target.dataset.unit ?? '', isOnItsUnitsWay(target))
    },
    [tree],
  )
  const scrollTo = (id: string): void => scrollToRow(canvas.current?.querySelector<HTMLElement>(`[data-unit="${CSS.escape(id)}"]`))

  // A match that was opened is a row of the tree: the units above it are open and show all their children, and once it is drawn it is scrolled to and has the focus the match had.
  const [found, setFound] = useState<UnitHit | undefined>(undefined)
  // The last match that was shown: a chart that is read again must not take the focus back to it.
  const shownHit = useRef<UnitHit | undefined>(undefined)
  const openHit = (hit: UnitHit): void => {
    const above = unitsAbove(tree, hit)
    unfold(above)
    setLimits((now) => ({ ...now, ...Object.fromEntries(above.map((id) => [id, Math.max(PAGE, tree.childrenOf(id).length)])) }))
    setFound(hit)
    if (hit.kind === 'unit') onSelect(hit.id)
    else onOpenPerson(hit.member.id, hit.unit)
  }
  useEffect(() => {
    if (found === undefined || found === shownHit.current || canvas.current === null) return
    shownHit.current = found
    // A unit's own row is the first that names it; a head of several units has a row in each, and theirs is the one in the unit they sit in.
    const target = Array.from(canvas.current.querySelectorAll<HTMLElement>('[data-row]')).find((row) => (found.kind === 'unit' ? row.dataset.unit === found.id : row.dataset.person === found.member.id && isUnder(row, found.unit)))
    scrollToRow(target)
    target?.querySelector<HTMLElement>('.unit-node, .unit-person-name')?.focus({ preventScroll: true })
  }, [found, scrollToRow])
  return (
    <TreeSearch chart={chart} tree={tree} onOpen={openHit}>
    <div className="unit-tree pane-scroll" ref={scroller} style={{ '--ind': `${INDENT}px` } as CSSProperties}>
      <div className="unit-stack-slot">
      <div className="unit-stack" ref={stackBox} role="group" aria-label={text.above}>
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
      </div>
      <div className="unit-canvas" ref={canvas} role="group" aria-label={text.treeLabel}>
        {rows.map((row) => {
          const style = { '--d': row.depth } as CSSProperties
          if (row.kind === 'more') {
            return (
              <div key={`more-${row.parent}`} className="unit-row" style={style} data-row="" data-more="" data-depth={row.depth} data-unit={row.parent}>
                <span className="unit-fold" />
                <button type="button" className="btn quiet" onClick={() => setLimits((now) => ({ ...now, [row.parent]: (now[row.parent] ?? PAGE) + PAGE }))}>
                  {text.showMore(Math.min(PAGE, row.rest), row.rest)}
                </button>
              </div>
            )
          }
          if (row.kind === 'person') {
            const { member } = row.card
            // stand-in-ok(routing): the unit a row of the tree is under, for the layout to read back; a person the org put in no unit is under none.
            const underUnit = row.unit ?? ''
            return (
              <div key={row.card.key} className="unit-row" style={style} data-row="" data-depth={row.depth} data-unit={underUnit} data-person={member.id}>
                <span className="unit-fold" />
                <span className="unit-person">
                  <Face label={member.label} kind={member.kind === 'agent' ? 'agent' : 'human'} size="sm" />
                  {member.kind === 'agent' ? <AgentDot state={agentStates.states.get(member.id)} isLoading={agentStates.isLoading} /> : null}
                  <button type="button" className="unit-name unit-person-name" aria-current={openedPerson === member.id ? 'true' : undefined} onClick={() => onOpenPerson(member.id, row.unit)}>
                    {member.label}
                  </button>
                </span>
                {member.kind === 'agent' ? <TalkToOrgAgent org={org} member={member.id} className="unit-talk" /> : null}
              </div>
            )
          }
          if (row.kind === 'seat') {
            const { seat } = row
            // stand-in-ok(routing): the unit a row of the tree is under, for the layout to read back; a seat placed in no unit is under none.
            const underUnit = row.unit ?? ''
            // A seat has nothing to open: its name, and that no one has joined it, on hover and to a screen reader.
            return (
              <div key={`seat-${seat.id}`} className="unit-row" style={style} data-row="" data-depth={row.depth} data-unit={underUnit} data-seat={seat.id}>
                <span className="unit-fold" />
                <span className="unit-person unit-seat" title={text.notJoined}>
                  <SeatCircle size={28} />
                  <span className="unit-name" aria-hidden="true">{seat.label}</span>
                  <span className="sr-only">{text.seatLabel(seat.label)}</span>
                </span>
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
                {marked?.has(row.id) === true ? <span className="unit-mark" role="img" title={t.unitPlugins.mark.title} aria-label={t.unitPlugins.mark.label}>!</span> : null}
                {row.depth >= SAYS_LEVEL_FROM ? <span className="unit-level">{text.level(row.depth + 1)}</span> : null}
              </button>
            </div>
          )
        })}
      </div>
    </div>
    </TreeSearch>
  )
}
