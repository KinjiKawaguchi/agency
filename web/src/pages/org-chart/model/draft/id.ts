import type { OrgDefinition } from '@/api/clientApi'
import { adds, entriesOf, type OrgChange } from './change'

const RESERVED = ['owner', 'board', 'unverified', 'rules']

export function availableName(id: string): boolean {
  return /^[a-z0-9][a-z0-9-]{0,39}$/.test(id) && !RESERVED.includes(id)
}

/** Include taken seats, node accounts and the runtime's reserved names as well as the current entries. */
function occupied(org: OrgDefinition, earlier: ReadonlySet<string> | undefined) {
  return new Set([
    ...RESERVED,
    ...org.people.flatMap((person) => [person.id, ...entriesOf(person.formerly)]),
    ...[...org.departments, ...org.teams, ...entriesOf(org.units), ...entriesOf(org.agents), ...entriesOf(org.seats), ...entriesOf(org.externals)].map((item) => item.id),
    ...entriesOf(org.retiredAgents), ...(earlier ?? []) /* stand-in-ok(index): known ids only. Missing history separately requires hardware. */,
  ])
}

export function checkNewId(org: OrgDefinition, id: string, earlier: ReadonlySet<string> | undefined) {
  if (!availableName(id) || occupied(org, earlier).has(id)) throw new Error('Unavailable organization id')
}

/**
 * Choose once when adding an entry, before it joins the list of changes. The caller supplies the random draw,
 * an integer in [0, 36⁴), so replay and undo never draw again. No attempt is made to transliterate a name.
 */
export function newOrgId(
  org: OrgDefinition, changes: readonly OrgChange[], kind: 'team' | 'agent' | 'place',
  label: string, draw: number, pastIds?: ReadonlySet<string>,
): string {
  if (!Number.isSafeInteger(draw) || draw < 0) throw new Error('Invalid id draw')
  const used = new Set([...occupied(org, pastIds), ...changes.filter(adds).map((one) => one.id)])
  const latin = label.replace(/[^A-Za-z0-9]+/g, '-').toLowerCase().replace(/^-|-$/g, '')
  const stem = latin || `${kind}-${(draw % 36 ** 4).toString(36).padStart(4, '0')}`
  for (let i = 1; ; i += 1) {
    const suffix = i === 1 ? '' : `-${i}`
    const candidate = stem.slice(0, 40 - suffix.length).replace(/-$/, '') + suffix
    if (!used.has(candidate)) return candidate
  }
}
