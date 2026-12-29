import type { OrgDefinition } from '@/api/clientApi'
import { draftOrg, type DraftFacts, type OrgChange } from './index'

const at = '2026-11-28T12:00:00Z'
const org: OrgDefinition = {
  org: 'acme', label: 'Acme', version: 3, prev: 'earlier', shape: 2,
  root: { account: 'root', publicKey: 'sample' },
  units: [{ id: 'dev', label: 'Dev' }, { id: 'api', label: 'API', parent: 'dev' }, { id: 'lab', label: 'Lab' }],
  agents: [{ id: 'build', label: 'Build', unit: 'api' }],
  people: [{ id: 'chief', label: 'Chief', account: 'root', department: null, role: 'member' }],
  seats: [{ id: 'design', label: 'Design', unit: 'api' }],
  departments: [], teams: [], revoked: [], at,
}
const known = { pastIds: new Set<string>(), pendingSeats: new Set<string>() }
const needs = (change: OrgChange, definition = org, facts: DraftFacts = known) =>
  draftOrg({ definition, digest: 'base' }, [change], at, facts).rows[0]?.needsHardware

it('does not assume that unseen history, claims or invitation links are empty', () => {
  const add: OrgChange = { kind: 'addTeam', id: 'web', label: 'Web' }
  const rename: OrgChange = { kind: 'renameSeat', id: 'design', label: 'Review' }
  expect(needs(add, org, {})).toBe(true)
  expect(needs(add)).toBe(false)
  expect(needs(rename, org, {})).toBe(true)
  expect(needs(rename, org, { pendingSeats: new Set(['design']) })).toBe(true)
  expect(needs(rename)).toBe(false)
  expect(needs({ ...rename, label: 'Chief' })).toBe(true)
  expect(needs({ ...rename, label: 'ROOT' })).toBe(true)
})

it('marks a move into delegated reach, without marking another change in the same draft', () => {
  const root = { ...org.root, delegations: [{ unit: 'lab', account: 'chief', publicKey: 'test', units: 2, agents: 2 }] }
  const base = { definition: { ...org, root }, digest: 'base' }
  const draft = draftOrg(base, [
    { kind: 'moveTeam', id: 'api', parent: 'lab' },
    { kind: 'setHead', id: 'api', head: 'build' },
    { kind: 'addTeam', id: 'test', label: 'Test', parent: 'lab' },
  ], at, known)
  expect(draft.rows.map((one) => one.needsHardware)).toEqual([true, false, false])
  expect(needs({ kind: 'moveAgent', id: 'build', unit: 'lab' }, base.definition)).toBe(true)
})

it('marks leaving a budget, including by detaching an agent', () => {
  const budget = { ...org, units: org.units?.map((unit) => unit.id === 'dev' ? { ...unit, weeklyBudgetUsd: 0 } : unit) }
  expect(needs({ kind: 'takeOut', id: 'build' }, budget)).toBe(true)
  expect(needs({ kind: 'moveTeam', id: 'api' }, budget)).toBe(true)
  expect(needs({ kind: 'moveAgent', id: 'build', unit: 'dev' }, budget)).toBe(false)
})

const team = { owner: 'chief', node: 'https://node.example' }
const withTeam = { ...org, units: [{ id: 'api', label: 'API', team }, { id: 'lab', label: 'Lab', team }] }

it('warns for a move of a delegation holder, even into a team with a hardware-only inbox', () => {
  const held = { unit: 'api', agent: 'build', publicKey: 'sample', units: [], agents: [], externals: [], weeklyBudgetCeilingUsd: 1 }
  const draft = { ...withTeam, root: { ...org.root, agentDelegations: [held] } }
  expect(needs({ kind: 'moveAgent', id: 'build', unit: 'lab' }, draft)).toBe(true)
  expect(needs({ kind: 'moveTeam', id: 'api', parent: 'lab' }, draft)).toBe(true)
})

it('adds the agent to a described team without altering its owner or other participant names', () => {
  const add: OrgChange = { kind: 'addAgent', id: 'planner', label: 'Planner', unit: 'api', participant: 'planner' }
  const described = { ...team, participants: { runner: 'build' }, talk: { custody: ['hardware', 'browser'] as ('hardware' | 'browser')[] } }
  const definition = { ...org, units: [{ id: 'api', label: 'API', team: described }] }
  const draft = draftOrg({ definition, digest: 'base' }, [add], at, known)
  expect(draft.definition.units?.[0]?.team).toEqual({ ...described, participants: { runner: 'build', planner: 'planner' } })
  expect(draft.rows[0]?.needsHardware).toBe(true)
  expect(draft.rows[0]?.en).toContain('participant')
  expect(draft.rows[0]?.ja).toContain('planner')
  expect(needs(add, withTeam)).toBe(false)
  expect(() => needs(add, org)).toThrow(/team with an owner/)
  expect(() => needs({ ...add, participant: 'rules' }, definition)).toThrow(/valid runtime name/)
  expect(() => needs({ ...add, participant: 'runner' }, definition)).toThrow(/Participant name/)
  const ordinary = draftOrg({ definition, digest: 'base' }, [{ ...add, participant: undefined }], at, known)
  expect(ordinary.rows[0]?.needsHardware).toBe(false)
  expect(ordinary.definition.units).toEqual(definition.units)
})

it('removes unreachable participants on a move and leaves valid and unrelated names in place', () => {
  const move: OrgChange = { kind: 'moveAgent', id: 'build', unit: 'lab' }
  const from = { id: 'api', label: 'API', team: { ...team, participants: { runner: 'build' } } }
  const to = { id: 'lab', label: 'Lab', team }
  const definition = { ...org, units: [from, to] }
  const draft = draftOrg({ definition, digest: 'base' }, [move], at, known)
  expect(draft.definition.units?.[0]?.team).toEqual(team)
  expect(draft.definition.units?.[1]?.team).toEqual(team)
  expect(draft.rows[0]?.en).toContain('runner')
  expect(draft.rows[0]?.ja).toContain('runner')
  expect(needs(move, definition)).toBe(false)
  const collision = { ...to, team: { ...team, participants: { build: 'design' } } }
  const present = { ...definition, units: [from, collision] }
  const kept = draftOrg({ definition: present, digest: 'base' }, [move], at, known)
  expect(kept.definition.units?.[1]).toEqual(collision)
  const outside = draftOrg({ definition, digest: 'base' }, [{ kind: 'takeOut', id: 'build' }], at, known)
  expect(outside.definition.units).toEqual(definition.units)
})
