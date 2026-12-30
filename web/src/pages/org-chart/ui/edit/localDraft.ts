import { createContext, useContext, useRef, useState } from 'react'
import type { DraftBase } from '../../../../../../bindings/DraftBase'
import { useI18n } from '@/i18n'
import { draftOrg, newOrgId, undoChange, type OrgChange } from '@/rootchange/draft'
import '@/i18n/areas/chartEdit'

export type Moving = { kind: 'agent' | 'team'; id: string; label: string }

export function useLocalDraft(base: DraftBase) {
  const { t, locale } = useI18n()
  // stand-in-ok(device): edits kept in this browser until the viewer leaves
  const [changes, setChanges] = useState<readonly OrgChange[]>([])
  const [error, warn] = useState<string>()
  const held = useRef<Moving | undefined>(undefined)
  // The preview has no clock or write of its own. A fresh timestamp belongs to the eventual submission.
  const preview = (list: readonly OrgChange[]) => draftOrg(base, list, base.definition.at)
  const draft = preview(changes)
  const idFor = (kind: 'team' | 'agent' | 'place', label: string) =>
    newOrgId(base.definition, changes, kind, label, crypto.getRandomValues(new Uint32Array(1))[0] as number)
  const update = (list: readonly OrgChange[]) => {
    try {
      preview(list)
      setChanges(list)
      warn(undefined)
      return true
    } catch {
      warn(t.chartEdit.failed)
      return false
    }
  }
  const put = (change: OrgChange) => {
    const earlier = changes.filter((one) => one.kind !== change.kind || one.id !== change.id)
    const restore = (change.kind === 'moveAgent' && base.definition.agents?.some((one) => one.id === change.id && one.unit === change.unit))
      || (change.kind === 'moveTeam' && base.definition.units?.some((one) => one.id === change.id && one.parent === change.parent))
      || (change.kind === 'setHead' && base.definition.units?.some((one) => one.id === change.id && one.head === change.head))
      || (change.kind === 'renameSeat' && base.definition.seats?.some((one) => one.id === change.id && one.label === change.label))
    return update(restore ? earlier : [...earlier, change])
  }
  const undo = (change: OrgChange) => {
    const result = undoChange(base, changes, changes.indexOf(change))
    if (result.ok) return update(result.changes)
    const conflict = draft.rows.find((row) => row.change === result.conflict)
    warn(conflict === undefined ? t.chartEdit.failed : t.chartEdit.conflict(conflict[locale]))
    return false
  }
  return { ...draft, base, changes, idFor, error, held, put, undo, update, marked: markedUnits(base, changes) }
}

/** The old parent must still show that a team or an agent is leaving it, even with that branch folded. */
function markedUnits({ definition }: DraftBase, changes: readonly OrgChange[]) {
  return new Set(changes.flatMap((change) => {
    switch (change.kind) {
      case 'renameTeam':
      case 'setTeamNode':
      case 'removeBrowserAccess':
      case 'endDelegation': return [change.id]
      case 'deleteEmptyTeam': return [change.id, definition.units?.find(item => item.id === change.id)?.parent]
      case 'setAgentJob': return [definition.agents?.find(item => item.id === change.id)?.unit]
      case 'takeOut':
      case 'moveAgent': return [definition.agents?.find((agent) => agent.id === change.id)?.unit, 'unit' in change ? change.unit : undefined]
      case 'moveTeam': return [change.id, definition.units?.find((unit) => unit.id === change.id)?.parent, change.parent]
      case 'addTeam': return [change.parent]
      case 'setHead': return [change.id]
      case 'renameSeat': return [definition.seats?.find((seat) => seat.id === change.id)?.unit]
      case 'addSeat':
      case 'addAgent': return [change.unit]
    }
  }))
}

type Editor = ReturnType<typeof useLocalDraft>
export const Context = createContext<Editor | null>(null)
export function useDraft() {
  const value = useContext(Context)
  if (!value) throw new Error('Missing chart editor')
  return value
}

/** A drop and a keyboard choice have the same destinations. A subtree cannot be moved into itself. */
export function canMove({ definition }: Editor, item: Moving, to?: string): boolean {
  if (item.kind === 'agent') return to !== undefined && definition.agents?.some((one) => one.id === item.id && one.unit !== to) === true
  const from = definition.units?.find((one) => one.id === item.id)
  if (!from || from.parent === to) return false
  let id = to
  for (let depth = 1; id !== undefined; depth += 1) {
    if (depth >= 16 || id === item.id) return false
    const unit = definition.units?.find((one) => one.id === id)
    if (!unit) return false
    id = unit.parent
  }
  return true
}

export function move(draft: Editor, item: Moving, to?: string) {
  if (!canMove(draft, item, to)) return false
  if (item.kind === 'team') return draft.put({ kind: 'moveTeam', id: item.id, ...(to === undefined ? {} : { parent: to }) })
  return to !== undefined && draft.put({ kind: 'moveAgent', id: item.id, unit: to })
}
