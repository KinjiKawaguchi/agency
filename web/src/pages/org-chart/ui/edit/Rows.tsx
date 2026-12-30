import { useState, type ReactNode, type CSSProperties } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import type { DraftRow, OrgChange } from '@/rootchange/draft'
import { printable } from '@/shared/printable'
import type { Row } from '../../model/unitModel'
import type { RowEditor } from '../tree/Editable'
import { Add, Rename, TeamTools } from './Add'
import { Grip } from './Picker'
import { canMove, move, useDraft } from './localDraft'
import '@/i18n/areas/chartEdit'

function Target({ unit, children }: { unit?: string; children: ReactNode }) {
  const draft = useDraft()
  const [over, setOver] = useState(false)
  return (
    <div className="chart-tools" data-over={over || undefined} onDragLeave={() => setOver(false)}
      onDragOver={(event) => {
        const item = draft.held.current
        if (!item || !canMove(draft, item, unit)) return
        event.preventDefault()
        event.dataTransfer.dropEffect = 'move'
        setOver(true)
      }} onDrop={(event) => {
        event.preventDefault()
        setOver(false)
        const item = draft.held.current
        draft.held.current = undefined
        if (item) move(draft, item, unit)
      }}>
      {children}
    </div>
  )
}

function Undo({ change, label }: { change: OrgChange; label: string }) {
  const { undo } = useDraft()
  return <IconButton icon="undo" label={label} onClick={() => undo(change)} />
}

function Hardware() {
  const { t } = useI18n()
  return <span role="img" aria-label={t.chartEdit.hardware} title={t.chartEdit.hardware} className="chart-hardware"><Icon name="key" /></span>
}

function previewLabel(draft: ReturnType<typeof useDraft>, change: OrgChange) {
  const { definition } = draft
  if ('label' in change) return change.label
  if (change.kind === 'moveTeam') return definition.units?.find((one) => one.id === change.id)?.label
  const id = change.kind === 'setHead' ? change.head : change.id
  return definition.people.find((person) => person.id === id)?.label ?? definition.agents?.find((agent) => agent.id === id)?.label
}

function Preview({ row, depth, isReadOnly }: { row: DraftRow; depth: number; isReadOnly: boolean }) {
  const draft = useDraft()
  const { t, locale } = useI18n()
  const w = t.chartEdit
  const { change, mark } = row
  const name = printable(previewLabel(draft, change) ?? change.id)
  const team = change.kind === 'addTeam' || change.kind === 'moveTeam'
  const icon = team ? 'org-chart' : change.kind === 'setHead' ? 'head' : change.kind === 'addSeat' ? 'person' : 'agent'
  const tag = change.kind === 'setHead' ? w.head : mark === 'added' ? w.added : w.moved
  const content = <>
    <div className="chart-future" style={{ '--d': depth } as CSSProperties}>
      <Icon name={icon} /><b title={row[locale]}>{name}</b><small>{tag}</small>{row.needsHardware && <Hardware />}
    </div>
    {change.kind === 'addTeam' && !isReadOnly && <Add unit={change.id} name={name} />}
    <Undo change={change} label={mark === 'added' ? w.undoAdd(name) : w.undo(name)} />
  </>
  return <>
    {change.kind === 'addTeam' && !isReadOnly ? <Target unit={change.id}>{content}</Target> : <div className="chart-tools">{content}</div>}
    {change.kind === 'addTeam' && <Coming unit={change.id} depth={depth + 1} isReadOnly={isReadOnly} />}
  </>
}

/** Only additions nest here. A moved team keeps its own subtree, crossed out at its original position. */
function Coming({ unit, depth, isReadOnly = false }: { unit?: string; depth: number; isReadOnly?: boolean }) {
  const { rows } = useDraft()
  return rows.map((row) => {
    const change = row.change
    const shown = 'parent' in change || change.kind === 'addTeam' || change.kind === 'moveTeam' ? change.parent === unit
      : 'unit' in change ? change.unit === unit : change.kind === 'setHead' && change.id === unit
    return shown ? <Preview key={change.kind + change.id} row={row} depth={depth} isReadOnly={isReadOnly} /> : null
  })
}

function Root({ children }: { children: ReactNode }) {
  const { definition } = useDraft()
  return <Target>{children}<Add name={printable(definition.label)} /></Target>
}

function Handle({ row }: { row: Row }) {
  const { changes, definition } = useDraft()
  if (row.kind === 'unit') {
    const unit = definition.units?.find((one) => one.id === row.id)
    if (!unit) return null
    return <Grip item={{ kind: 'team', id: row.id, label: printable(unit.label) }} />
  }
  if (row.kind !== 'person' || row.card.isCopy || row.card.member.kind !== 'agent') return null
  const { id, label } = row.card.member
  if (changes.some((one) => one.id === id && one.kind === 'takeOut')) return null
  return <Grip item={{ kind: 'agent', id, label }} />
}

function EditedRow({ row, children }: { row: Row; children: ReactNode }) {
  const draft = useDraft()
  const { t } = useI18n()
  const w = t.chartEdit
  if (row.kind === 'unit') {
    const unit = draft.definition.units?.find((one) => one.id === row.id)
    if (!unit) return children
    const name = printable(unit.label)
    const moved = draft.changes.find((one) => one.kind === 'moveTeam' && one.id === row.id)
    const changed = draft.marked.has(row.id)
    return (
      <Target unit={row.id}>
        {children}
        {changed && <small className="chart-mark" data-gone={moved ? '' : undefined}>{w.changed}</small>}
        <Add name={name} unit={row.id} />
        {moved ? <Undo change={moved} label={w.restore(name)} /> : <TeamTools unit={row.id} name={name} />}
      </Target>
    )
  }
  if (row.kind === 'seat') {
    const detail = draft.rows.find(({ change }) => change.kind === 'renameSeat' && change.id === row.seat.id)
    const rename = detail?.change
    return <div className="chart-tools">{children}
      {rename?.kind === 'renameSeat' && <small className="chart-mark">{rename.label}</small>}
      {detail?.needsHardware && <Hardware />}
      <Rename seat={row.seat} />
    </div>
  }
  if (row.kind !== 'person' || row.card.isCopy || row.card.member.kind !== 'agent') return children
  const { id, label } = row.card.member
  const gone = draft.rows.find(({ change }) => change.id === id && (change.kind === 'takeOut' || change.kind === 'moveAgent'))
  return <div className="chart-tools" data-gone={gone ? '' : undefined}>
    {children}
    {gone?.needsHardware && <Hardware />}
    {gone ? <Undo change={gone.change} label={w.restore(label)} /> : row.unit !== undefined &&
      <IconButton icon="close" label={w.remove(label)} onClick={() => draft.put({ kind: 'takeOut', id })} />}
  </div>
}

export function newPlace(draft: ReturnType<typeof useDraft>, id: string, unit: string | undefined) {
  if (!draft.changes.some((change) => change.id === id && (change.kind === 'moveAgent' || change.kind === 'takeOut'))) return undefined
  const actual = draft.definition.agents?.find((agent) => agent.id === id)?.unit
  const label = draft.definition.units?.find((one) => one.id === actual)?.label
  return { isAlso: actual !== unit, sitsIn: label === undefined ? undefined : printable(label) }
}

// Each open unit gets its additions after the last descendant, before its next sibling.
const orderRows = (rows: readonly Row[], views: readonly ReactNode[], isReadOnly: boolean) => {
  let open: readonly { depth: number; unit: string }[] = []
  return rows.flatMap((row, index) => {
    if (row.kind === 'unit' && (row.isOpen || !row.hasChildren)) open = [{ depth: row.depth, unit: row.id }, ...open]
    const next = rows[index + 1]
    const tail = open.filter(({ depth }) => !next || depth >= next.depth)
      .map(({ depth, unit }) => <Coming key={'end-' + unit} unit={unit} depth={depth + 2} isReadOnly={isReadOnly} />)
    open = open.slice(tail.length)
    return [views[index], ...tail]
  })
}

export const editRows: RowEditor = {
  ordered: (rows, views) => orderRows(rows, views, false),
  end: () => <Coming depth={1} />,
  grip: (row) => <Handle row={row} />,
  wrap: (row, children) => <EditedRow row={row}>{children}</EditedRow>,
  root: (children) => <Root>{children}</Root>,
}

function PreviewOriginal({ row, children }: { row: Row; children: ReactNode }) {
  const { changes } = useDraft()
  const { t } = useI18n()
  const original = row.kind === 'person' && !row.card.isCopy && row.card.member.kind === 'agent' ? row.card.member : undefined
  const moved = original && changes.find((one) => one.id === original.id && (one.kind === 'moveAgent' || one.kind === 'takeOut'))
  return !original || !moved ? children : <div className="chart-tools" data-gone="">
    {children}
    <Undo change={moved} label={t.chartEdit.restore(original.label)} />
  </div>
}

/** The adjacent chart is inert while a team settings panel is open. Its draft shows where the settings' edits go. */
export const previewRows: RowEditor = {
  ordered: (rows, views) => orderRows(rows, views, true),
  end: () => <Coming depth={1} isReadOnly />,
  grip: () => null,
  wrap: (row, children) => <PreviewOriginal row={row}>{children}</PreviewOriginal>,
  root: (children) => children,
}
