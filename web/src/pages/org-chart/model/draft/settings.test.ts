import { describe, expect, it } from 'vitest'
import type { OrgDefinition } from '@/api/clientApi'
import { draftOrg, undoChange, type OrgChange } from './index'

const at = '2026-12-26T12:00:00Z'
const held = { unit: 'dev', agent: 'helper', publicKey: 'sample', units: [], agents: [], externals: [], weeklyBudgetCeilingUsd: 40 }
const org: OrgDefinition = {
  org: 'acme', label: 'Acme', version: 4, prev: 'earlier', shape: 2, at,
  root: { account: 'root', publicKey: 'test', delegations: [{ unit: 'dev', account: 'owner', publicKey: 'fixture', units: 3, agents: 5 }], agentDelegations: [held] },
  units: [
    { id: 'dev', label: 'Development', team: { node: 'https://a.example', owner: 'member', talk: { custody: ['hardware', 'browser'] } } },
    { id: 'ops', label: 'Operations', team: { node: 'https://b.example' } },
    { id: 'empty', label: 'Empty' },
  ],
  nodes: [{ label: 'Other', origin: 'https://other.example' }],
  agents: [{ id: 'helper', label: 'Helper', unit: 'dev' }],
  people: [{ id: 'member', label: 'Member', account: 'owner', department: null, role: 'member' }],
  departments: [], teams: [], revoked: [],
}
const base = { definition: org, digest: 'previous' }
const change = (edit: OrgChange, definition = org) => draftOrg({ ...base, definition }, [edit], at)
const remove: OrgChange = { kind: 'deleteEmptyTeam', id: 'empty' }

describe('the settings and the chart share a draft', () => {
  it('uses the nodes already running teams in the signed base, even after moving the last team off a node', () => {
    const edits: OrgChange[] = [
      { kind: 'setTeamNode', id: 'dev', node: 'https://b.example' },
      { kind: 'setTeamNode', id: 'ops', node: 'https://a.example' },
      { kind: 'renameTeam', id: 'ops', label: 'Services' },
      { kind: 'removeBrowserAccess', id: 'dev' },
      { kind: 'addTeam', id: 'infra', label: 'Infra', parent: 'dev' },
    ]
    const before = structuredClone({ base, edits })
    const { definition, rows } = draftOrg(base, edits, at)
    expect({ base, edits }).toEqual(before)
    expect(definition).toMatchObject({ version: 5, prev: 'previous' })
    expect(definition.units?.[0]?.team).toEqual({ owner: 'member', node: 'https://b.example', talk: { custody: ['hardware'] } })
    expect(definition.units?.[1]).toEqual({ id: 'ops', label: 'Services', team: { node: 'https://a.example' } })
    expect(rows[0]?.en).toContain('https://a.example')
    expect(rows[2]?.ja).toContain('Services')
    expect(rows[2]?.needsHardware).toBe(false)
    expect(rows[3]?.needsHardware).toBe(false)
    expect(undoChange(base, edits, 2).changes).toEqual(edits.filter((_, index) => index !== 2))
  })

  it('refuses an unused node, invalid names and edits to absent settings', () => {
    expect(() => change({ kind: 'setTeamNode', id: 'dev', node: 'https://other.example' })).toThrow()
    const absent: OrgChange = { kind: 'setTeamNode', id: 'dev', node: 'https://other.example' }
    expect(undoChange(base, [remove, absent], 0)).toMatchObject({ ok: false, conflict: absent })
    expect(() => change({ kind: 'setTeamNode', id: 'empty', node: 'https://b.example' })).toThrow()
    for (const label of [' ', 'a'.repeat(81), 'a\u202eb', 'a\nb', '\0', '\ud800']) {
      expect(() => change({ kind: 'renameTeam', id: 'dev', label })).toThrow()
    }
    expect(() => change({ kind: 'removeBrowserAccess', id: 'ops' })).toThrow()
    const restrict: OrgChange = { kind: 'removeBrowserAccess', id: 'dev' }
    expect(() => change(restrict, change(restrict).definition)).toThrow()
  })

  it('ends one delegation at a time and leaves empty lists out of the definition', () => {
    const person: OrgChange = { kind: 'endDelegation', id: 'dev', account: 'owner' }
    const agent: OrgChange = { kind: 'endDelegation', id: 'dev', agent: 'helper' }
    const first = change(person)
    expect(first.definition.root.delegations).toBeUndefined()
    expect(first.definition.root.agentDelegations).toEqual([held])
    const both = draftOrg(base, [agent, person], at)
    expect(both.definition.root).toEqual({ account: 'root', publicKey: 'test' })
    expect(both.rows[0]?.en).toContain('Helper')
    expect(both.rows.map((row) => row.needsHardware)).toEqual([false, false])
    expect(both.rows[1]?.ja).toContain('Member')
    expect(() => change({ ...agent, id: 'ops' })).toThrow()
    expect(() => change(person, first.definition)).toThrow()
  })
})

it('does not end a delegation that still has another delegation under it', () => {
  const child = { ...held, agent: 'runner', unit: 'empty', under: 'dev' }
  const root = { ...org.root, agentDelegations: [held, child] }
  const definition = { ...org, root, agents: [...org.agents!, { id: 'runner', label: 'Runner', unit: 'empty' }] }
  const end: OrgChange = { kind: 'endDelegation', id: 'dev', agent: 'helper' }
  expect(() => change(end, definition)).toThrow('depends on this one')
  const edits: OrgChange[] = [{ kind: 'endDelegation', id: 'empty', agent: 'runner' }, end]
  expect(draftOrg({ ...base, definition }, edits, at).definition.root.agentDelegations).toBeUndefined()
  expect(undoChange({ ...base, definition }, edits, 0)).toMatchObject({ ok: false, conflict: end })
})

it('deletes only an empty team and keeps an edit that another edit depends on', () => {
  expect(change(remove).definition.units).toEqual(org.units?.slice(0, 2))
  expect(() => change({ ...remove, id: 'dev' })).toThrow()
  const add: OrgChange = { kind: 'addTeam', id: 'nested', label: 'Nested', parent: 'empty' }
  const move: OrgChange = { kind: 'moveTeam', id: 'nested', parent: 'ops' }
  expect(() => draftOrg(base, [add, remove], at)).toThrow()
  expect(undoChange(base, [add, move, remove], 1)).toMatchObject({ ok: false, conflict: remove })
  expect(() => change(remove, { ...org, seats: [{ id: 'member-seat', label: 'Seat', unit: 'empty' }] })).toThrow()
  expect(() => change(remove, { ...org, people: org.people.map((one) => ({ ...one, unit: 'empty' })) })).toThrow()
  const participants = { helper: 'helper' }
  const team = { node: 'https://a.example', owner: 'member', participants }
  const units = org.units?.map((one) => one.id === 'empty' ? { ...one, team } : one)
  expect(() => change(remove, { ...org, units, agents: [{ id: 'helper', label: 'Helper' }] })).toThrow()
  const root = { ...org.root, agentDelegations: [{ ...held, units: ['empty'] }] }
  expect(() => change(remove, { ...org, root })).toThrow()
  expect(() => change(remove, { ...org, agents: [{ id: 'helper', label: 'Helper', unit: 'empty' }] })).toThrow()
})

it('flags leaving a proof, including a change in mode or keys, and allows gaining or keeping one', () => {
  const proof = { mode: 'require' as const, keys: ['sample', 'other'] }
  const node = { origin: 'https://a.example', label: 'A', proof }
  const other = { origin: 'https://b.example', label: 'B', proof }
  const edit: OrgChange = { kind: 'setTeamNode', id: 'dev', node: 'https://b.example' }
  const team = { node: 'https://A.example:443/' }
  const units = org.units?.map((one) => one.id === 'dev' ? { ...one, team } : one)
  const warn = (nodes: OrgDefinition['nodes']) => change(edit, { ...org, units, nodes }).rows[0]?.needsHardware
  expect(warn([])).toBe(false)
  expect(warn([other])).toBe(false)
  expect(warn([node, other])).toBe(false)
  expect(warn([node])).toBe(true)
  expect(warn([node, { ...other, proof: { ...proof, mode: 'warn' } }])).toBe(true)
  for (const keys of [['sample'], ['other', 'sample'], ['sample', 'another']]) {
    expect(warn([node, { ...other, proof: { ...proof, keys } }])).toBe(true)
  }
})

it('flags deletion when a team has a node proof, its own budget or a plan budget, including zero', () => {
  const node = { origin: 'https://a.example', label: 'A', proof: { mode: 'warn' as const, keys: ['sample'] } }
  const unit = { id: 'empty', label: 'Empty', team: { node: node.origin } }
  const allocation = { newFeature: 100, improvement: 0, maintenance: 0, debt: 0, incident: 0 }
  const plan = { allocation, weeklyBudgetUsd: 0 }
  expect(change(remove).rows[0]?.needsHardware).toBe(false)
  expect(change(remove, { ...org, units: [unit], nodes: [node] }).rows[0]?.needsHardware).toBe(true)
  expect(change(remove, { ...org, units: [{ ...unit, weeklyBudgetUsd: 0 }] }).rows[0]?.needsHardware).toBe(true)
  expect(change(remove, { ...org, units: [{ ...unit, plan }] }).rows[0]?.needsHardware).toBe(true)
})
