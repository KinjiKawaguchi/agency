import type { OrgDefinition } from '@/api/clientApi'
import type { TeamSetting } from './settings'

export type OrgChange =
  | TeamSetting
  /** Omit job to return the choice to the team's node. */
  | { kind: 'setAgentJob'; id: string; job?: string }
  /** An entry on the chart only. No runtime, owner or participants are assigned to a new unit. */
  | { kind: 'addTeam'; id: string; label: string; parent?: string }
  /** Assign a runtime name only when supplied explicitly. */
  | { kind: 'addAgent'; id: string; label: string; unit: string; job?: string; participant?: string }
  | { kind: 'addSeat'; id: string; label: string; unit: string }
  | { kind: 'renameSeat'; id: string; label: string }
  | { kind: 'moveTeam'; id: string; parent?: string }
  | { kind: 'moveAgent'; id: string; unit: string }
  | { kind: 'takeOut'; id: string }
  | { kind: 'setHead'; id: string; head: string }

/** Missing evidence is different from an empty set. The node still determines the custody of the whole draft. */
export interface DraftFacts {
  /** Ids from all earlier versions. Omit if any version is missing or the history is out of date. */
  pastIds?: ReadonlySet<string>
  /** Seats with a pending claim or an open claim link or invitation. */
  pendingSeats?: ReadonlySet<string>
}

export interface DraftRow {
  change: OrgChange
  mark: 'added' | 'moved' | 'changed' | 'crossedOut'
  ja: string
  en: string
  needsHardware: boolean
}

export interface OrgDraft {
  definition: OrgDefinition
  rows: readonly DraftRow[]
}

export function adds(change: OrgChange): boolean {
  return change.kind === 'addAgent' || change.kind === 'addTeam' || change.kind === 'addSeat'
}

/** A new team goes away with what depended on it. Undoing a move leaves the existing entry in place. */
export function withoutChange(changes: readonly OrgChange[], index: number): readonly OrgChange[] {
  if (!changes[index]) return changes
  const removed = changes[index]
  const left = changes.filter((_, i) => i !== index)
  if (!adds(removed)) return left
  const dependent = (change: OrgChange): boolean =>
    change.id === removed.id
    || ('unit' in change && change.unit === removed.id)
    || ('parent' in change && change.parent === removed.id)
    || (change.kind === 'setHead' && change.head === removed.id)
  const nested = left.filter((change) => dependent(change) && adds(change))
  return nested.reduce<readonly OrgChange[]>((all, child) => withoutChange(all, all.indexOf(child)), left).filter((change) => !dependent(change))
}

/** A complete definition leaves empty lists out. Do not add them back to the body unless they receive an entry. */
export const entriesOf = <T>(items: readonly T[] | undefined): readonly T[] => items ?? [] // stand-in-ok(optional): omitted empty lists of a definition in units
