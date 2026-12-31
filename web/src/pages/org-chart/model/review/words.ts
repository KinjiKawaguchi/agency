import type { DraftBase } from '../../../../../../bindings/DraftBase'
import type { OrgDefinition } from '@/api/clientApi'
import { canonicalJson, type Json } from '@/shared/signed-text'
import { printable } from '@/shared/printable'
import type { OrgChange, OrgDraft } from '../draft'
import { changedParticipants, withParticipants } from '../draft/participants'
import { row } from '../draft/rows'
import { describedSetting } from './settings'

type Named = { id: string }
type Section = 'agents' | 'units' | 'seats'
type Entry = NonNullable<OrgDefinition[Section]>[number]

/** Independently reconstruct only the fields a sentence says. A match on a path alone would cover an unwanted field in an addition. */
function write(org: OrgDefinition, section: Section, id: string, field: string, value: string | undefined): OrgDefinition {
  const entries = org[section]
  if (!entries?.some((one) => one.id === id)) throw new Error('Missing entry')
  const list = entries.map((one) => {
    if (one.id !== id) return one
    const kept = Object.entries(one).filter(([key]) => key !== field)
    return Object.fromEntries(value === undefined ? kept : [...kept, [field, value]])
  })
  return { ...org, [section]: list }
}

function add(org: OrgDefinition, section: Section, entry: Entry): OrgDefinition {
  const entries = org[section]
  return { ...org, [section]: entries ? [...entries, entry] : [entry] }
}

function described(org: OrgDefinition, change: OrgChange): OrgDefinition {
  const { id } = change
  switch (change.kind) {
    case 'addTeam': return add(org, 'units', { id, label: change.label, ...(change.parent === undefined ? {} : { parent: change.parent }) })
    case 'addSeat': return add(org, 'seats', { id, label: change.label, unit: change.unit })
    case 'addAgent': return add(org, 'agents', { id, label: change.label, unit: change.unit, ...(change.job === undefined ? {} : { job: change.job }) })
    case 'moveTeam': return write(org, 'units', id, 'parent', change.parent)
    case 'setHead': return write(org, 'units', id, 'head', change.head)
    case 'moveAgent': return write(org, 'agents', id, 'unit', change.unit)
    case 'takeOut': return write(org, 'agents', id, 'unit', undefined)
    case 'renameSeat': return write(org, 'seats', id, 'label', change.label)
    default: throw new Error('The review does not know this edit')
  }
}

function byId(entries: readonly Named[]): Map<string, Named> {
  const by = new Map(entries.map((entry) => [entry.id, entry]))
  if (by.size !== entries.length) throw new Error('Repeated id')
  return by
}

export const canonical = (value: unknown): string => canonicalJson(value as Json)
const key = (value: string) => /^[a-zA-Z0-9_-]+$/.test(value) ? value : canonical(value)
const object = (value: unknown): value is Record<string, unknown> => value !== null && typeof value === 'object' && !Array.isArray(value)

// Delegations have no entry id. The node compares these lists as whole values.
function difference(place: string, before: unknown, after: unknown): string[] {
  if (before === after) return []
  if (before === undefined) return [printable(`${place}: add ${canonical(after)}`)]
  if (after === undefined) return [printable(`${place}: remove ${canonical(before)}`)]
  if (object(before) && object(after)) {
    return [...new Set([...Object.keys(before), ...Object.keys(after)])].sort().flatMap((name) =>
      difference(`${place}.${key(name)}`, Object.hasOwn(before, name) ? before[name] : undefined, Object.hasOwn(after, name) ? after[name] : undefined))
  }
  if (canonical(before) === canonical(after)) return []
  return [printable(`${place}: ${canonical(before)} → ${canonical(after)}`)]
}

function changesIn(section: Section, before: OrgDefinition, after: OrgDefinition): string[] {
  const was = before[section]
  const now = after[section]
  if (was === now) return []
  if (!was || !now) return difference(section, was, now)
  const left = byId(was)
  const right = byId(now)
  return [...new Set([...left.keys(), ...right.keys()])].sort().flatMap((id) =>
    difference(`${section}[${key(id)}]`, left.get(id), right.get(id)))
}

export function expectedWords(base: DraftBase, draft: OrgDraft): string[] {
  const next = draft.rows.reduce((before, detail) => {
    const setting = describedSetting(base.definition, before, detail)
    if (setting) return setting
    const after = withParticipants(described(before, detail.change), detail.change)
    const shown = row(before, detail.change, detail.needsHardware, changedParticipants(before, after))
    if (shown.en !== detail.en || shown.ja !== detail.ja || shown.mark !== detail.mark) throw new Error('Undescribed change')
    return after
  }, base.definition)
  const expected = { ...next, version: base.definition.version + 1, prev: base.digest, at: draft.definition.at }
  if (canonical(expected) !== canonical(draft.definition)) throw new Error('The list does not describe the draft')
  return (['agents', 'root', 'seats', 'units'] as const).flatMap(section => section === 'root'
    ? difference('root', base.definition.root, next.root)
    : changesIn(section, base.definition, next))
}

export function matchWords(base: DraftBase, draft: OrgDraft, words: readonly string[]): boolean {
  try {
    const expected = expectedWords(base, draft)
    return expected.length > 0 && expected.length === words.length && expected.every((line, index) => line === words[index])
  } catch {
    return false
  }
}
