import { above } from './apply'
import { describe, expect, it } from 'vitest'
import type { OrgDefinition } from '@/api/clientApi'
import { draftOrg, undoChange, type OrgChange } from './index'

const at = '2026-11-28T12:00:00Z'
const definition: OrgDefinition = {
  org: 'acme', label: 'Acme', version: 3, prev: 'earlier', shape: 2,
  root: { account: 'root', publicKey: 'sample' },
  units: [{ id: 'dev', label: 'Development' }, { id: 'ops', label: 'Operations' }, { id: 'api', label: 'API', parent: 'dev' }],
  agents: [{ id: 'build', label: 'Build', unit: 'api', job: 'Builds' }],
  people: [{ id: 'chief', label: 'Chief', account: 'root', department: null, role: 'member', formerly: ['earlier-seat'] }],
  departments: [], teams: [], revoked: [], at: '2026-11-27T12:00:00Z',
}
const base = { definition, digest: 'previous' }
const known = { pastIds: new Set<string>(), pendingSeats: new Set<string>() }

describe('changes to the same organization', () => {
  it('keeps the base untouched and names all the edits in one next version', () => {
    const changes: OrgChange[] = [
      { kind: 'addTeam', id: 'mobile', label: 'Mobile', parent: 'dev' },
      { kind: 'addAgent', id: 'tests', label: 'Tests', unit: 'mobile', job: 'Run tests' },
      { kind: 'addSeat', id: 'place-7k3f', label: '受付', unit: 'mobile' },
      { kind: 'setHead', id: 'mobile', head: 'tests' },
      { kind: 'moveTeam', id: 'api', parent: 'ops' },
      { kind: 'moveAgent', id: 'build', unit: 'mobile' },
    ]
    const before = structuredClone({ base, changes })
    const draft = draftOrg(base, changes, at, known)
    expect({ base, changes }).toEqual(before)
    expect(draft.definition).toEqual({
      ...definition, version: 4, prev: 'previous', at,
      units: [
        { id: 'dev', label: 'Development' }, { id: 'ops', label: 'Operations' }, { id: 'api', label: 'API', parent: 'ops' },
        { id: 'mobile', label: 'Mobile', parent: 'dev', head: 'tests' },
      ],
      agents: [
        { id: 'build', label: 'Build', unit: 'mobile', job: 'Builds' },
        { id: 'tests', label: 'Tests', unit: 'mobile', job: 'Run tests' },
      ],
      seats: [{ id: 'place-7k3f', label: '受付', unit: 'mobile' }],
    })
    expect(draft.rows.map((one) => one.mark)).toEqual(['added', 'added', 'added', 'changed', 'moved', 'moved'])
    expect(draft.rows.every((one) => !one.needsHardware)).toBe(true)
    expect(draft.rows[0]?.en).toContain('Mobile')
    expect(draft.rows[2]?.ja).toContain('受付')
    expect(draft.rows[2]?.en).toContain('place-7k3f')
    expect(undoChange(base, changes, 0).changes).toEqual([changes[4]])
  })

  it('keeps an agent and its work when taking it out, and undoes just this row', () => {
    const changes: OrgChange[] = [{ kind: 'setHead', id: 'api', head: 'chief' }, { kind: 'takeOut', id: 'build' }]
    const draft = draftOrg(base, changes, at)
    expect(draft.definition.agents).toEqual([{ id: 'build', label: 'Build', job: 'Builds' }])
    expect(draft.rows[1]?.mark).toBe('crossedOut')
    expect(undoChange(base, changes, 1).changes).toEqual([changes[0]])
    expect(draftOrg(base, [], at).definition).toBe(definition)
  })
})

it('refuses an older shape, reused ids, unknown references, a cycle and an invalid label', () => {
  expect(above(definition, undefined)).toEqual([])
  expect(() => above(definition, '')).toThrow(/Unknown/)
  const move: OrgChange = { kind: 'moveTeam', id: 'dev', parent: 'api' }
  expect(() => draftOrg(base, [move], at)).toThrow(/itself/)
  expect(() => draftOrg({ ...base, definition: { ...definition, shape: undefined } }, [move], at)).toThrow(/units/)
  expect(() => draftOrg(base, [{ ...move, parent: 'missing' }], at)).toThrow(/Unknown/)
  expect(() => draftOrg(base, [{ kind: 'addTeam', id: 'bad id', label: 'Team' }], at)).toThrow(/id/)
  expect(() => draftOrg(base, [{ kind: 'addTeam', id: 'old', label: 'Team' }], at, { pastIds: new Set(['old']) })).toThrow(/id/)
  expect(() => draftOrg(base, [{ kind: 'addAgent', id: 'qa', label: 'QA\u202e', unit: 'api' }], at)).toThrow(/printable/)
  expect(() => draftOrg(base, [{ kind: 'setHead', id: 'api', head: 'unknown' }], at)).toThrow(/Unknown/)
  expect(() => draftOrg(base, [move], '2026-11-25T00:00:00Z')).toThrow(/time/)
})

it('drops the dependants of a nested addition and keeps the ids and order of independent additions', () => {
  const changes: OrgChange[] = [
    { kind: 'addTeam', id: 'web', label: 'Web' },
    { kind: 'addTeam', id: 'tools', label: 'Tools', parent: 'web' },
    { kind: 'addSeat', id: 'writer', label: 'Writer', unit: 'tools' },
    { kind: 'addAgent', id: 'qa', label: 'QA', unit: 'tools' },
    { kind: 'setHead', id: 'dev', head: 'qa' },
    { kind: 'moveTeam', id: 'api', parent: 'tools' },
    { kind: 'addTeam', id: 'web-2', label: 'Web' },
    { kind: 'moveAgent', id: 'build', unit: 'web-2' },
  ]
  const remaining = undoChange(base, changes, 0).changes
  expect(remaining).toEqual(changes.slice(6))
  expect(draftOrg(base, remaining, at).definition.agents?.[0]?.unit).toBe('web-2')
})

it('leaves product, model, reasoning and instructions out of additions and preserves the rest of the base', () => {
  const add = { kind: 'addAgent' as const, id: 'qa', label: 'QA', unit: 'api', runsOn: { product: 'other' }, brief: 'Instructions' }
  const next = draftOrg(base, [add], at, known).definition
  expect(next.agents?.at(-1)).toEqual({ id: 'qa', label: 'QA', unit: 'api' })
  expect(next.units).toEqual(definition.units)
  expect(next.root).toEqual(definition.root)
  expect(next.seats).toBeUndefined()
})

it('declines an undo that puts one team inside itself and identifies the move in the way', () => {
  const changes: OrgChange[] = [
    { kind: 'moveTeam', id: 'api' },
    { kind: 'moveTeam', id: 'dev', parent: 'api' },
  ]
  expect(draftOrg(base, changes, at).rows).toHaveLength(2)
  expect(undoChange(base, changes, 0)).toMatchObject({ ok: false, changes, conflict: changes[1] })
  expect(undoChange(base, changes, 1)).toEqual({ ok: true, changes: changes.slice(0, 1) })
})

it('declines to leave a removal behind when an agent started without a team', () => {
  const start = { ...base, definition: { ...definition, agents: [{ id: 'build', label: 'Build' }] } }
  const changes: OrgChange[] = [
    { kind: 'moveAgent', id: 'build', unit: 'dev' },
    { kind: 'takeOut', id: 'build' },
  ]
  expect(draftOrg(start, changes, at).rows).toHaveLength(2)
  expect(undoChange(start, changes, 0)).toMatchObject({ ok: false, changes, conflict: changes[1] })
})
