import type { CSSProperties, ReactNode } from 'react'
import type { PersonState } from '@/api/teamview'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { Face } from '@/people/Face'
import { PlainButton } from '@/shared/ui/plain-button'
import { HeadBadge, SeatBadge } from '../badges'
import { SeatCircle } from '../SeatCircle'
import { PAGE, type Row, type UnitTree } from '../../model/unitModel'
import { memberNamed, WhoCard } from '@/entities/participant'
import type { AgentStates } from '@/entities/presence'
import '@/shared/ui/theme.css'
import '../units.css'
import '@/i18n/areas/orgUnits'
import '@/i18n/areas/talk'

/** From this level on, a row says its level, since the steps no longer say it (the tree slides left as it is read). */
const SAYS_LEVEL_FROM = 4

type RowOf<Kind extends Row['kind']> = Extract<Row, { kind: Kind }>

/** What the rows of one tree share: what is open, and what a press on a row does. */
export interface RowActions {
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
  onMore: (parent: string) => void
  /** The way to talk to an agent, at the end of its row. */
  talkTo: (agent: string) => ReactNode
}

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

interface RowFrameProps {
  depth: number
  /** The levels whose line goes on past this row (`linesOf`). */
  lines: readonly number[]
  /** The unit the row is of or under, for the tree to read back from what is drawn. */
  unit: string
  marks?: Readonly<Record<`data-${string}`, string>>
  children: ReactNode
}

/** A row at its level, with the lines that lead to it from the unit above and the ones that pass it. */
function RowFrame({ depth, lines, unit, marks, children }: RowFrameProps) {
  return (
    <div className="unit-row" style={{ '--d': depth } as CSSProperties} data-row="" data-depth={depth} data-unit={unit} {...marks}>
      {lines.map((level) => (
        <i key={level} className="unit-line" style={{ '--at': level } as CSSProperties} aria-hidden="true" />
      ))}
      {depth === 0 ? null : <i className="unit-elbow" style={{ '--at': depth - 1 } as CSSProperties} aria-hidden="true" />}
      {children}
    </div>
  )
}

function UnitRow({ row, lines, actions }: { row: RowOf<'unit'>; lines: readonly number[]; actions: RowActions }) {
  const { t } = useI18n()
  const text = t.orgUnits
  const unit = actions.tree.units.get(row.id)
  if (unit === undefined) return null
  return (
    <RowFrame depth={row.depth} lines={lines} unit={row.id}>
      {row.hasChildren ? (
        <IconButton icon="open" className="unit-fold" aria-expanded={row.isOpen} label={row.isOpen ? text.fold(unit.label) : text.unfold(unit.label)} onClick={() => actions.onToggle(row.id)} />
      ) : (
        <span className="unit-fold" />
      )}
      <PlainButton look="bare" className="unit-node" aria-current={actions.selected === row.id ? 'true' : undefined} title={unit.label} onClick={() => actions.onSelect(row.id)}>
        <span className="unit-name">{unit.label}</span>
        {actions.marked?.has(row.id) === true ? <span className="unit-mark" role="img" title={t.orgUnits.brokenRule.title} aria-label={t.orgUnits.brokenRule.label}>!</span> : null}
        {row.depth >= SAYS_LEVEL_FROM ? <span className="unit-level">{text.level(row.depth + 1)}</span> : null}
      </PlainButton>
    </RowFrame>
  )
}

function PersonRow({ row, lines, actions }: { row: RowOf<'person'>; lines: readonly number[]; actions: RowActions }) {
  const { member, role, isCopy, sitsIn } = row.card
  const isAgent = member.kind === 'agent'
  // stand-in-ok(routing): the unit a row of the tree is under, for the layout to read back; a person the org put in no unit is under none.
  const underUnit = row.unit ?? ''
  const state = isAgent ? actions.agentStates.states.get(member.id) : undefined
  return (
    <RowFrame depth={row.depth} lines={lines} unit={underUnit} marks={{ 'data-person': member.id }}>
      <span className="unit-fold" />
      {/* The button of the name is stretched over all of this, and the card stands beside it. */}
      <span className="unit-person" data-hover-card-name="">
        <WhoCard who={memberNamed(actions.org, member, state)}>
          <Face label={member.label} kind={isAgent ? 'agent' : 'human'} size="sm" />
          {isAgent ? <AgentDot state={state} isLoading={actions.agentStates.isLoading} /> : null}
          <PlainButton look="bare" className="unit-name unit-person-name" aria-current={actions.openedPerson === member.id ? 'true' : undefined} onClick={() => actions.onOpenPerson(member.id, row.unit)}>
            {member.label}
          </PlainButton>
          {role === undefined ? null : <HeadBadge isAlso={isCopy} sitsIn={sitsIn?.label} />}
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
    <RowFrame depth={row.depth} lines={lines} unit={underUnit} marks={{ 'data-seat': seat.id }}>
      <span className="unit-fold" />
      <span className="unit-person unit-seat">
        <SeatCircle size={28} />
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
    <RowFrame depth={row.depth} lines={lines} unit={row.parent} marks={{ 'data-more': '' }}>
      <span className="unit-fold" />
      <PlainButton look="ghost" className="unit-more" onClick={() => actions.onMore(row.parent)}>
        {t.orgUnits.showMore(Math.min(PAGE, row.rest), row.rest)}
      </PlainButton>
    </RowFrame>
  )
}

/** One row of the tree, whatever it is of. */
export function TreeRow({ row, lines, actions }: { row: Row; lines: readonly number[]; actions: RowActions }) {
  if (row.kind === 'unit') return <UnitRow row={row} lines={lines} actions={actions} />
  if (row.kind === 'person') return <PersonRow row={row} lines={lines} actions={actions} />
  if (row.kind === 'seat') return <SeatRow row={row} lines={lines} actions={actions} />
  return <MoreRow row={row} lines={lines} actions={actions} />
}

/** What tells one row of a tree from another, over a new drawing. */
export function keyOfRow(row: Row): string {
  if (row.kind === 'more') return `more-${row.parent}`
  if (row.kind === 'person') return row.card.key
  return row.kind === 'seat' ? `seat-${row.seat.id}` : row.id
}
