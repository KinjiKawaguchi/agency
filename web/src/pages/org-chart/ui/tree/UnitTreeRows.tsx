import type { CSSProperties, ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import { HeadBadge, SeatBadge } from '../badges'
import { OnlyButton } from './only'
import { RowFace, UnitMarks, WaitingMark } from './rowParts'
import { SeatCircle } from '../SeatCircle'
import { PAGE, type Row, type UnitTree } from '../../model/unitModel'
import { waitingInUnit } from '../../model/waitingInUnit'
import { memberNamed, WhoCard } from '@/entities/participant'
import type { AgentStates } from '@/entities/presence'
import '@/shared/ui/theme.css'
import '../units.css'
import '@/i18n/areas/orgUnits'

/** From this level on, a row says its level, since the steps no longer say it (the tree slides left as it is read). */
const SAYS_LEVEL_FROM = 4

type RowOf<Kind extends Row['kind']> = Extract<Row, { kind: Kind }>

/** What the rows of one tree share: what is open, and what a press on a row does. */
export interface RowActions {
  edit?: import('./Editable').RowEditor | undefined
  mark?: import('./Editable').UnitMarker | undefined
  /** Whether a search has narrowed the tree: all it left is open, and nothing folds. */
  isNarrowed: boolean
  /** The unit the tree shows alone, if it does. */
  root: string | undefined
  /** Shows one unit alone. */
  onOnly: (unit: string) => void
  org: string
  tree: UnitTree
  selected: string | undefined
  openedPerson: string | undefined
  openedSeat: string | undefined
  agentStates: AgentStates
  marked: ReadonlySet<string> | undefined
  onSelect: (unit: string) => void
  onOpenPerson: (member: string, unit: string | undefined) => void
  onOpenSeat: (seat: string, unit: string | undefined) => void
  onToggle: (unit: string) => void
  /** The unit that is closing: its rows are still drawn while they shrink away. */
  closing: string | undefined
  /** Whether a row is growing into its place or shrinking out of it. */
  motionOf: (row: Row) => 'come' | 'go' | undefined
  onMore: (parent: string) => void
  /** The way to talk to an agent, at the end of its row. */
  talkTo: (agent: string) => ReactNode
}

interface RowFrameProps {
  depth: number
  underOrg: boolean
  /** The levels whose line goes on past this row (`linesOf`). */
  lines: readonly number[]
  /** The unit the row is of or under, for the tree to read back from what is drawn. */
  unit: string
  marks?: Readonly<Record<`data-${string}`, string | undefined>>
  motion: 'come' | 'go' | undefined
  children: ReactNode
}

/** A row at its level, with the lines that lead to it from the unit above and the ones that pass it. */
function RowFrame({ depth, underOrg, lines, unit, marks, motion, children }: RowFrameProps) {
  // The organization adds one drawn step without changing a unit's own level or the stack above it.
  const indent = depth + (underOrg ? 1 : 0)
  return (
    <div className="unit-row" style={{ '--d': indent } as CSSProperties} data-row="" data-depth={depth} data-unit={unit} data-motion={motion} inert={motion === 'go'} {...marks}>
      {lines.map((level) => (
        <i key={level} className="unit-line" style={{ '--at': level } as CSSProperties} aria-hidden="true" />
      ))}
      {indent === 0 ? null : <i className="unit-elbow" style={{ '--at': indent - 1 } as CSSProperties} aria-hidden="true" />}
      {children}
    </div>
  )
}

function UnitRow({ row, lines, actions }: { row: RowOf<'unit'>; lines: readonly number[]; actions: RowActions }) {
  const { t } = useI18n()
  const text = t.orgUnits
  const unit = actions.tree.units.get(row.id)
  if (unit === undefined) return null
  const isOpen = row.isOpen && actions.closing !== row.id
  const isOnLead = isOpen && actions.tree.peopleOf(row.id).some((card) => card.role === 'team' && !card.isCopy)
  const waiting = !isOpen ? unit.waiting : isOnLead ? undefined : waitingInUnit(actions.tree, row.id)
  const pending = actions.mark?.(row.id)
  return (
    <RowFrame depth={row.depth} underOrg={actions.root === undefined} lines={lines} unit={row.id} motion={actions.motionOf(row)}>
      {row.hasChildren ? (
        <IconButton icon="open" className="unit-fold" aria-expanded={isOpen} label={isOpen ? text.fold(unit.label) : text.unfold(unit.label)} disabled={actions.isNarrowed} onClick={() => actions.onToggle(row.id)} />
      ) : (
        <span className="unit-fold" />
      )}
      {actions.edit?.grip(row)}
      {/* A page of someone under the unit is open with the unit in the address: only their row is the one that is open. */}
      <PlainButton look="bare" className="unit-node" title={unit.label} aria-description={pending}
        aria-current={actions.selected === row.id && actions.openedPerson === undefined && actions.openedSeat === undefined ? 'true' : undefined}
        onClick={() => actions.onSelect(row.id)}>
        <span className="unit-name">{unit.label}</span>
        <UnitMarks tree={actions.tree} unit={row.id} isFolded={!isOpen} isBroken={actions.marked?.has(row.id) === true} />
        <WaitingMark count={waiting} />
        {pending && <small className="chart-mark" aria-hidden="true">{pending}</small>}
        {row.depth >= SAYS_LEVEL_FROM ? <span className="unit-level">{text.level(row.depth + 1)}</span> : null}
      </PlainButton>
      {!actions.edit && row.hasChildren && row.id !== actions.root ? <OnlyButton name={unit.label} onPress={() => actions.onOnly(row.id)} /> : null}
    </RowFrame>
  )
}

function PersonRow({ row, lines, actions }: { row: RowOf<'person'>; lines: readonly number[]; actions: RowActions }) {
  const { member, role, isCopy, sitsIn } = row.card
  const isAgent = member.kind === 'agent'
  const replaced = row.unit !== undefined && actions.edit?.replacedHead?.(row.unit)
  // Only a copy named by the replaced head goes away. Moving the agent elsewhere keeps the heads it still holds.
  if (isCopy && replaced) return null
  const place = isAgent ? actions.edit?.newPlace?.(member.id, row.unit) : undefined
  // stand-in-ok(routing): the unit a row of the tree is under, for the layout to read back; a person the org put in no unit is under none.
  const underUnit = row.unit ?? ''
  const state = isAgent ? actions.agentStates.states.get(member.id) : undefined
  return (
    <RowFrame depth={row.depth} underOrg={actions.root === undefined} lines={lines} unit={underUnit} marks={{ 'data-person': member.id, 'data-agent': isAgent ? '' : undefined }} motion={actions.motionOf(row)}>
      {actions.edit?.grip(row)}
      {/* The button of the name is stretched over all of this, and the card stands beside it. */}
      <span className="unit-person" data-hover-card-name="">
        <WhoCard who={memberNamed(actions.org, member, state)}>
          <RowFace label={member.label} isAgent={isAgent} state={state} isLoading={actions.agentStates.isLoading} />
          <PlainButton look="bare" className="unit-name unit-person-name" aria-current={actions.openedPerson === member.id ? 'true' : undefined} onClick={() => actions.onOpenPerson(member.id, row.unit)}>
            {member.label}
          </PlainButton>
          {role === undefined || replaced ? null : <HeadBadge isAlso={place ? place.isAlso : isCopy} sitsIn={place ? place.sitsIn : sitsIn?.label} />}
          {role === 'team' && !isCopy && row.unit !== undefined && !replaced ? <WaitingMark count={waitingInUnit(actions.tree, row.unit)} /> : null}
        </WhoCard>
      </span>
      {isAgent ? actions.talkTo(member.id) : null}
    </RowFrame>
  )
}

/** A place no one has taken: it opens its own page, as a person's row does theirs. */
function SeatRow({ row, lines, actions }: { row: RowOf<'seat'>; lines: readonly number[]; actions: RowActions }) {
  const { t } = useI18n()
  const { seat } = row
  // stand-in-ok(routing): the unit a row of the tree is under, for the layout to read back; a seat placed in no unit is under none.
  const underUnit = row.unit ?? ''
  return (
    <RowFrame depth={row.depth} underOrg={actions.root === undefined} lines={lines} unit={underUnit} marks={{ 'data-seat': seat.id }} motion={actions.motionOf(row)}>
      <span className="unit-person unit-seat">
        <SeatCircle size={28}><Icon name="person" /></SeatCircle>
        <PlainButton look="bare" className="unit-name unit-person-name" aria-label={t.orgUnits.seatLabel(seat.label)} aria-current={actions.openedSeat === seat.id ? 'true' : undefined} onClick={() => actions.onOpenSeat(seat.id, row.unit)}>
          {seat.label}
        </PlainButton>
        <SeatBadge />
      </span>
    </RowFrame>
  )
}

function MoreRow({ row, lines, actions }: { row: RowOf<'more'>; lines: readonly number[]; actions: RowActions }) {
  const { t } = useI18n()
  return (
    <RowFrame depth={row.depth} underOrg={actions.root === undefined} lines={lines} unit={row.parent} marks={{ 'data-more': '' }} motion={actions.motionOf(row)}>
      <span className="unit-fold" />
      <PlainButton look="ghost" className="unit-more" onClick={() => actions.onMore(row.parent)}>
        {t.orgUnits.showMore(Math.min(PAGE, row.rest), row.rest)}
      </PlainButton>
    </RowFrame>
  )
}

/** One row of the tree, whatever it is of. */
function OriginalRow({ row, lines, actions }: { row: Row; lines: readonly number[]; actions: RowActions }) {
  if (row.kind === 'unit') return <UnitRow row={row} lines={lines} actions={actions} />
  if (row.kind === 'person') return <PersonRow row={row} lines={lines} actions={actions} />
  if (row.kind === 'seat') return <SeatRow row={row} lines={lines} actions={actions} />
  return <MoreRow row={row} lines={lines} actions={actions} />
}

export function TreeRow(props: { row: Row; lines: readonly number[]; actions: RowActions }) {
  const original = <OriginalRow {...props} />
  return props.actions.edit ? props.actions.edit.wrap(props.row, original) : original
}

/** What tells one row of a tree from another, over a new drawing. */
export function keyOfRow(row: Row): string {
  if (row.kind === 'more') return `more-${row.parent}`
  if (row.kind === 'person') return row.card.key
  return row.kind === 'seat' ? `seat-${row.seat.id}` : row.id
}
