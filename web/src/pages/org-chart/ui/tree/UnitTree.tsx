import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { useFolding } from './foldState'
import { PlainButton } from '@/shared/ui/plain-button'
import { TalkToOrgAgent } from '@/features/talk-to'
import { linesOf } from './chartLines'
import type { AgentStates } from '@/entities/presence'
import { TreeSearch } from './TreeSearch'
import { keyOfRow, TreeRow, type RowActions } from './UnitTreeRows'
import { useTreeSearch } from './useTreeSearch'
import { Editable, type RowEditor, type UnitMarker } from './Editable'
import { OrgBranch } from './OrgBranch'
import { OnlyWay } from './only'
import { useStack } from './useStack'
import { useFoldMotion } from './useFoldMotion'
import { INDENT, PAGE, rootOf, rowsOf, treeOf } from '../../model/unitModel'
import '@/shared/ui/theme.css'
import '../units.css'
import '@/i18n/areas/orgUnits'

interface Props {
  org: string
  empty?: ReactNode
  chart: OrgChart
  /** The unit that is open, if any. */
  selected: string | undefined
  onSelect: (unit: string) => void
  /** Opens the settings of the organization itself, and whether they are open. */
  onOpenOrg: () => void
  isOrgOpen?: boolean
  /** Opens the page of a person or an agent, from the unit it was shown under (none for one the org put in no unit). */
  onOpenPerson: (member: string, unit: string | undefined) => void
  /** The member whose page is open, if any. */
  openedPerson?: string | undefined
  /** Opens the page of a seat, from the unit it was shown under (none for one placed in no unit). */
  onOpenSeat: (seat: string, unit: string | undefined) => void
  /** The seat whose page is open, if any. */
  openedSeat?: string | undefined
  /** What the teams say each agent is doing, as the node joined them to the agents of the org. */
  agentStates: AgentStates
  /** The units the node says a plugin's broken rule marks: the tree draws a mark for these and for no other. */
  marked?: ReadonlySet<string>
}

/** The rows in view and the folds to keep when a search ends. */
function useBranches({ org, chart, selected, openedPerson, openedSeat }: Props) {
  const [foldedOrg, setFoldedOrg] = useState(false)
  const tree = useMemo(() => treeOf(chart), [chart])
  const ids = useMemo(() => chart.units.map((unit) => unit.id), [chart])
  const { folded, toggle, unfold } = useFolding(org, ids)
  const [limits, setLimits] = useState<Readonly<Record<string, number>>>({})
  const [only, setOnly] = useState<string | undefined>(undefined)
  const root = rootOf(tree, only, { unit: selected, person: openedPerson, seat: openedSeat })
  const scroller = useRef<HTMLDivElement>(null)
  const { query, setQuery, narrowed } = useTreeSearch(chart, tree, scroller)
  const rows = useMemo(() => rowsOf(tree, folded, limits, narrowed, root), [tree, folded, limits, narrowed, root])
  const lines = useMemo(() => linesOf(rows.map((row) => row.depth + (root === undefined ? 1 : 0))), [rows, root])
  const { press, keepOpen, moves } = useFoldMotion(toggle)
  const motion = moves(rows, keyOfRow)
  const showPath = useCallback((unit: string) => {
    const path = tree.pathOf(unit)
    if (path.length === 0) return
    const parents = path.slice(0, -1)
    setFoldedOrg(false)
    unfold(parents.map((one) => one.id))
    setLimits((now) => {
      const missing = parents.filter(({ id }) => tree.childrenOf(id).length > (now[id] ?? PAGE))
      return missing.length === 0 ? now : { ...now, ...Object.fromEntries(missing.map(({ id }) => [id, tree.childrenOf(id).length])) }
    })
  }, [tree, unfold])
  const showOnly = (unit: string | undefined): void => {
    setFoldedOrg(false)
    if (unit !== undefined) {
      keepOpen(unit)
      unfold([unit])
    }
    setOnly(unit)
  }

  // What is opened while the words narrow the tree is still in it once they are gone: the units above are open and show all their children.
  const keepInTree = (unit: string | undefined, isItsOwn: boolean): void => {
    if (narrowed === undefined) return
    setFoldedOrg(false)
    if (unit === undefined) return
    const above = tree.pathOf(unit).slice(0, isItsOwn ? -1 : undefined).map((one) => one.id)
    unfold(above)
    setLimits((now) => ({ ...now, ...Object.fromEntries(above.map((id) => [id, Math.max(PAGE, tree.childrenOf(id).length)])) }))
  }
  return {
    tree, root, rows, lines, query, setQuery, scroller, narrowed, motion, keepInTree, showOnly, showPath,
    foldedOrg, toggleOrg: () => setFoldedOrg((current) => !current),
    toggleUnit: (unit: string) => press(unit, !folded.has(unit)),
    showMore: (parent: string) => setLimits((now) => ({ ...now, [parent]: (now[parent] ?? PAGE) + PAGE })),
  }
}

function actionsOf(props: Props, branches: ReturnType<typeof useBranches>): RowActions {
  const { org, selected, openedPerson, openedSeat, agentStates, marked, onSelect, onOpenPerson, onOpenSeat } = props
  const { tree, root, narrowed, motion, keepInTree, showOnly, toggleUnit, showMore } = branches
  return {
    root,
    onOnly: showOnly,
    isNarrowed: narrowed !== undefined,
    org,
    tree,
    selected,
    openedPerson,
    openedSeat,
    agentStates,
    marked,
    onSelect: (unit) => {
      keepInTree(unit, true)
      onSelect(unit)
    },
    onOpenPerson: (member, unit) => {
      keepInTree(unit, false)
      onOpenPerson(member, unit)
    },
    onOpenSeat: (seat, unit) => {
      keepInTree(unit, false)
      onOpenSeat(seat, unit)
    },
    onToggle: toggleUnit,
    closing: motion.closing,
    motionOf: motion.of,
    onMore: showMore,
    talkTo: (agent) => <TalkToOrgAgent org={org} member={agent} className="unit-talk" />,
  }
}

/**
 * The tree of an org's units, whole and as deep as the org is. Each level steps right by the same width; as the list scrolls into a deep branch the
 * tree slides left with it, so that the row being read stays near the left edge, and the units above it that slid out of sight stay on top, a few
 * of them, with a count of the levels they hide. Many children of one unit come a page at a time.
 */
export function UnitTree(props: Props) {
  const state = useBranches(props)
  return (
    <Editable chart={props.chart} org={props.org}>
      {(edit, mark) => !edit && props.empty ? props.empty : <TreeView props={props} state={state} edit={edit} mark={mark} />}
    </Editable>
  )
}

function TreeView({ props, state, edit, mark }: { props: Props; state: ReturnType<typeof useBranches>; edit: RowEditor | undefined; mark: UnitMarker | undefined }) {
  const { t } = useI18n()
  const text = t.orgUnits
  const { tree, root, rows, lines, query, setQuery, scroller, narrowed, showOnly, foldedOrg, toggleOrg } = state
  const { canvas, stackBox, scrollTo, hidden, shown, hiddenUpTo } = useStack(tree, root, rows, scroller)
  const currentUnit = props.openedPerson === undefined && props.openedSeat === undefined ? props.selected : undefined
  useCurrentUnit(currentUnit, state, canvas)
  const actions = { ...actionsOf(props, state), edit, mark }
  const views = rows.map((row, index) => (
    <TreeRow key={keyOfRow(row)} row={row} lines={lines[index] as readonly number[]} actions={actions} />
  ))
  const branches = edit ? edit.ordered(rows, views) : views
  const isNothing = narrowed !== undefined && rows.length === 0
  return (
    <>
      <TreeSearch query={query} onChange={setQuery} isNothing={isNothing} />
      {root === undefined ? null : <OnlyWay org={props.chart.label} tree={tree} root={root} onShow={showOnly} />}
      <div className="unit-tree pane-scroll" ref={scroller} style={{ '--ind': `${INDENT}px` } as CSSProperties}>
        <div className="unit-stack-slot">
          <div className="unit-stack" ref={stackBox} role="group" aria-label={text.above}>
            {hiddenUpTo === undefined ? null : (
              <PlainButton look="bare" className="unit-anc more" onClick={() => scrollTo(hiddenUpTo.id)}>
                {text.moreAbove(hidden)}
              </PlainButton>
            )}
            {shown.map((unit, index) => (
              <PlainButton key={unit.id} look="bare" className="unit-anc" style={{ paddingLeft: index * 10 }} onClick={() => scrollTo(unit.id)}>
                {index === 0 ? '' : '└ '}
                {unit.label}
              </PlainButton>
            ))}
          </div>
        </div>
        <div className="unit-canvas" ref={canvas} role="group" aria-label={text.treeLabel}>
          {root === undefined ? (
            <OrgBranch name={props.chart.label} searching={narrowed !== undefined} folded={foldedOrg} edit={edit} onToggle={toggleOrg}
              pending={mark?.()} isOpen={props.isOrgOpen === true} onOpen={props.onOpenOrg}>{branches}</OrgBranch>
          ) : branches}
        </div>
      </div>
    </>
  )
}

/** Reveal the current team after navigation, without moving the tree while the viewer scrolls it. */
function useCurrentUnit(
  unit: string | undefined,
  { scroller, rows, showPath }: ReturnType<typeof useBranches>,
  canvas: ReturnType<typeof useStack>['canvas'],
) {
  const shownPath = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (unit === shownPath.current) return
    shownPath.current = unit
    if (unit !== undefined) showPath(unit)
  }, [unit, showPath])
  const revealed = useRef<string | undefined>(undefined)
  useLayoutEffect(() => {
    if (unit === undefined) revealed.current = undefined
    const view = scroller.current
    const target = canvas.current?.querySelector<HTMLElement>('.unit-node[aria-current="true"]')
    if (unit === undefined || unit === revealed.current || !view || !target || view.clientHeight === 0) return
    const frame = view.getBoundingClientRect()
    const row = target.getBoundingClientRect()
    const top = frame.top + Number.parseFloat(getComputedStyle(view).getPropertyValue('--stack'))
    if (row.top < top) view.scrollTop += row.top - top
    else if (row.bottom > frame.bottom) view.scrollTop += row.bottom - frame.bottom
    revealed.current = unit
  }, [unit, rows, canvas, scroller])
}
