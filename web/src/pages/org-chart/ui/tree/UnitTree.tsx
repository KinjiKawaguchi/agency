import { useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { useFolding } from './foldState'
import { PlainButton } from '@/shared/ui/plain-button'
import { TalkToOrgAgent } from '@/features/talk-to'
import { linesOf } from './chartLines'
import type { AgentStates } from '@/entities/presence'
import { TreeSearch } from './TreeSearch'
import { keyOfRow, TreeRow, type RowActions } from './UnitTreeRows'
import { useNarrowed } from './useTreeSearch'
import { AtPlace } from './AtPlace'
import { InPane, usePane } from './pane'
import { Editable, useWhyFixed, type RowEditor, type UnitMarker } from './Editable'
import { OrgBranch } from './OrgBranch'
import { OnlyButton, OnlyWay } from './only'
import { useStack } from './useStack'
import { useFoldMotion } from './useFoldMotion'
import { INDENT, PAGE, rootOf, rowsOf, treeOf } from '../../model/unitModel'
import '@/shared/ui/theme.css'
import '../units.css'
import '@/i18n/areas/orgUnits'

interface Props {
  org: string
  /** What an organization without a unit says. */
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
  const own = usePane()
  const shared = useContext(InPane)
  const pane = shared ?? own
  const isAlone = pane.only?.org === org
  const root = rootOf(tree, isAlone ? pane.only?.unit : undefined, { unit: selected, person: openedPerson, seat: openedSeat })
  const narrowed = useNarrowed(chart, tree, pane.query, shared !== undefined)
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
    // Alone in its pane an organization is whole again; among others it is then what is shown alone.
    pane.showOnly(unit === undefined && shared === undefined ? undefined : { org, unit })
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
    tree, root, isAlone, rows, lines, pane, shared, narrowed, motion, keepInTree, showOnly, showPath,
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
  // Among others the row of an organization with no unit says which one that is.
  const empty = state.shared === undefined ? props.empty : undefined
  return (
    <Editable chart={props.chart} org={props.org}>
      {(edit, mark) => !edit && empty ? empty : <TreeView props={props} state={state} edit={edit} mark={mark} />}
    </Editable>
  )
}

interface ViewProps {
  props: Props
  state: ReturnType<typeof useBranches>
  edit: RowEditor | undefined
  mark: UnitMarker | undefined
}

/** The rows under what is over them: the search and the way are the tree's own, or those of the pane it stands in with others. */
function TreeView(view: ViewProps) {
  const { props, state: { tree, root, isAlone, rows, narrowed, pane, shared, showOnly } } = view
  const way = root === undefined && !(shared && isAlone) ? null : (
    <OnlyWay org={props.chart.label} tree={tree} root={root} onShow={showOnly} onWhole={() => pane.showOnly(undefined)} isAmongOthers={shared !== undefined} />
  )
  if (shared) return <><AtPlace place="way">{way}</AtPlace><Rows {...view} /></>
  return (
    <>
      <TreeSearch query={pane.query} onChange={pane.setQuery} isNothing={narrowed !== undefined && rows.length === 0} />
      {way}
      <TreeScroller box={pane.scroller}><Rows {...view} /></TreeScroller>
    </>
  )
}

/** The box that scrolls the rows, of one tree or of several. */
export function TreeScroller({ box, children }: { box: RefObject<HTMLDivElement | null>; children: ReactNode }) {
  return <div className="unit-tree pane-scroll" ref={box} style={{ '--ind': `${INDENT}px` } as CSSProperties}>{children}</div>
}

function Rows({ props, state, edit, mark }: ViewProps) {
  const { t } = useI18n()
  const text = t.orgUnits
  const { tree, root, isAlone, rows, lines, pane, shared, narrowed, showOnly, foldedOrg, toggleOrg } = state
  const { canvas, stackBox, scrollTo, hidden, shown, hiddenUpTo } = useStack(tree, root, rows, pane.scroller, { isAmongOthers: shared !== undefined, isFolded: foldedOrg && root === undefined && narrowed === undefined })
  const currentUnit = props.openedPerson === undefined && props.openedSeat === undefined ? props.selected : undefined
  useCurrentUnit(currentUnit, state, canvas)
  const fixed = useWhyFixed(props.org, props.chart)
  const actions = { ...actionsOf(props, state), edit, mark }
  const views = rows.map((row, index) => (
    <TreeRow key={keyOfRow(row)} row={row} lines={lines[index] as readonly number[]} actions={actions} />
  ))
  const branches = edit ? edit.ordered(rows, views) : views
  const { label } = props.chart
  return (
    <>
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
          <OrgBranch name={label} searching={narrowed !== undefined} folded={foldedOrg} edit={edit} onToggle={toggleOrg} fixed={fixed} empty={shared && props.empty}
            only={shared && !edit && !isAlone && rows.length > 0 ? <OnlyButton name={label} onPress={() => showOnly(undefined)} /> : null}
            pending={mark?.()} isOpen={props.isOrgOpen === true} onOpen={props.onOpenOrg}>{branches}</OrgBranch>
        ) : branches}
      </div>
    </>
  )
}

/** Reveal the current team after navigation, without moving the tree while the viewer scrolls it. */
function useCurrentUnit(
  unit: string | undefined,
  { pane: { scroller }, shared, rows, showPath }: ReturnType<typeof useBranches>,
  canvas: ReturnType<typeof useStack>['canvas'],
) {
  const shownPath = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (unit === shownPath.current) return
    shownPath.current = unit
    if (unit !== undefined) showPath(unit)
  }, [unit, showPath])
  const revealed = useRef<string | undefined>(undefined)
  // The organizations above are still to grow or shrink into place until each has been read.
  const isSettled = shared === undefined || shared.isSettled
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
    if (isSettled) revealed.current = unit
  }, [unit, rows, canvas, scroller, isSettled])
}
