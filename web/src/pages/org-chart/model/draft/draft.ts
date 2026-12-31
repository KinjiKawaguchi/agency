import type { DraftBase } from '../../../../../../bindings/DraftBase'
import { changedParticipants, withParticipants } from './participants'
import { apply } from './apply'
import { withoutChange, type DraftFacts, type OrgChange, type OrgDraft } from './change'
import { row } from './rows'
import { hardwareHint } from './hardware'
import { checkNode } from './settings'

function advance(current: OrgDraft, change: OrgChange, facts: DraftFacts): OrgDraft {
  const before = current.definition
  const next = withParticipants(apply(before, change, facts), change)
  const participants = changedParticipants(before, next)
  const detail = row(before, change, hardwareHint(before, next, change, facts, participants), participants)
  return { definition: next, rows: [...current.rows, detail] }
}

/**
 * Replay on the supplied base. A newer base requires an explicit rebuild and a fresh review. No id, clock,
 * request or signature is made here. Only the next version carries the new timestamp and predecessor.
 */
export function draftOrg(base: DraftBase, changes: readonly OrgChange[], at: string, facts: DraftFacts = {}): OrgDraft {
  const { definition } = base
  if (changes.length === 0) return { definition, rows: [] }
  if (definition.shape !== 2) throw new Error('Expected an organization written in units')
  if (!Number.isSafeInteger(definition.version + 1) || !Number.isFinite(Date.parse(at)) || Date.parse(at) < Date.parse(definition.at)) {
    throw new Error('Invalid draft version or time')
  }
  const draft = changes.reduce<OrgDraft>((current, change) => {
    checkNode(definition, change)
    return advance(current, change, facts)
  }, { definition, rows: [] })
  return { ...draft, definition: { ...draft.definition, version: definition.version + 1, prev: base.digest, at } }
}

export type UndoResult =
  | { ok: true; changes: readonly OrgChange[] }
  | { ok: false; changes: readonly OrgChange[]; conflict: OrgChange; cause: unknown }

/** Replay the remaining edits on the same base. A move can be the reason a later move is possible.
 * If undo would invalidate another edit, keep the original list and identify that edit for the caller. */
export function undoChange(base: DraftBase, changes: readonly OrgChange[], index: number, facts: DraftFacts = {}): UndoResult {
  const remaining = withoutChange(changes, index)
  let draft: OrgDraft = { definition: base.definition, rows: [] }
  for (const change of remaining) {
    try {
      checkNode(base.definition, change)
      draft = advance(draft, change, facts)
    } catch (cause) {
      return { ok: false, changes, conflict: change, cause }
    }
  }
  return { ok: true, changes: remaining }
}
