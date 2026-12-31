import vectors from '../../../../../../testdata/settings-approval.vectors.json' with { type: 'json' }
import type { OrgDefinition } from '@/api/clientApi'
import { draftOrg, type OrgChange } from '../draft'
import { canonical, expectedWords, matchWords } from './words'

const base = { definition: vectors.definition as OrgDefinition, digest: 'a'.repeat(64) }
const make = (changes: OrgChange[]) => draftOrg(base, changes, '2026-12-22T12:00:00Z')

it('refuses even matching lines for an unused node, a nonempty team and a delegation with a dependent', () => {
  const forged = (index: number, add: (body: OrgDefinition) => OrgDefinition) => {
    const { changes, words } = vectors.cases[index]!
    const draft = make(changes as OrgChange[])
    const altered = { ...base, definition: add(base.definition) }
    expect(matchWords(altered, { ...draft, definition: add(draft.definition) }, words)).toBe(false)
  }
  forged(1, body => ({ ...body, units: body.units?.filter(unit => unit.id !== 'ops') }))
  forged(5, body => ({ ...body, seats: [{ id: 'seat', label: 'Seat', unit: 'empty' }] }))
  const child = { ...base.definition.root.agentDelegations![0]!, unit: 'apps', under: 'ops' }
  const draft = make([{ kind: 'endDelegation', id: 'ops', agent: 'runner' }])
  const original = base.definition.root.agentDelegations![0]!
  const altered = { ...base, definition: { ...base.definition, root: { ...base.definition.root, agentDelegations: [original, child] } } }
  const definition = { ...draft.definition, root: { ...draft.definition.root, agentDelegations: [child] } }
  const line = `root.agentDelegations: ${canonical([original, child])} → ${canonical([child])}`
  expect(matchWords(altered, { ...draft, definition }, [line])).toBe(false)
})

it('reconstructs each setting and the combined draft in the exact order written by the node', () => {
  expect(vectors.cases).toHaveLength(8)
  for (const { changes, words } of vectors.cases) {
    const draft = make(changes as OrgChange[])
    expect(expectedWords(base, draft)).toEqual(words)
    expect(matchWords(base, draft, words)).toBe(true)
    expect(matchWords(base, draft, words.slice(1))).toBe(false)
    expect(matchWords(base, draft, [...words, words[0]!])).toBe(false)
    for (const field of ['en', 'ja', 'mark'] as const) {
      const rows = draft.rows.map(row => ({ ...row, [field]: 'wrong' }))
      expect(matchWords(base, { ...draft, rows }, words)).toBe(false)
    }
  }
})

it('refuses a reordered or omitted root change and any extra change to a reviewed object', () => {
  const { changes, words } = vectors.cases.at(-1)!
  const draft = make(changes as OrgChange[])
  const { definition } = draft
  expect(matchWords(base, draft, words.toReversed())).toBe(false)
  expect(matchWords(base, draft, words.filter(word => !word.startsWith('root.')))).toBe(false)
  for (const extra of [
    { root: { ...definition.root, account: 'someone-else' } },
    { agents: definition.agents?.map(agent => ({ ...agent, brief: 'More' })) },
    { units: definition.units?.map(unit => ({ ...unit, head: 'runner' })) },
  ]) expect(matchWords(base, { ...draft, definition: { ...definition, ...extra } }, words)).toBe(false)
})

it('accepts removing the job, the last delegation and the last unit without introducing empty fields', () => {
  const changes: OrgChange[] = [{ kind: 'setAgentJob', id: 'runner' }, { kind: 'endDelegation', id: 'apps', account: 'lead' }, { kind: 'endDelegation', id: 'ops', account: 'other' }]
  expect(expectedWords(base, make(changes))).toMatchObject(['agents[runner].job: remove "Check"', expect.stringMatching(/^root.delegations: remove /)])
  const empty = { ...base, definition: { ...base.definition, units: [{ id: 'empty', label: 'Empty' }] } }
  const draft = draftOrg(empty, [{ kind: 'deleteEmptyTeam', id: 'empty' }], empty.definition.at)
  expect(expectedWords(empty, draft)).toEqual(['units: remove [{"id":"empty","label":"Empty"}]'])
})
