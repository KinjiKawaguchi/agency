import type { DraftBase } from '../../../../../../bindings/DraftBase'
import { draftOrg, type OrgChange } from '../draft'

export const base: DraftBase = {
  digest: 'a'.repeat(64),
  definition: {
    org: 'studio', label: 'Studio', version: 4, shape: 2, at: '2026-11-21T12:00:00Z', prev: 'earlier',
    root: { account: 'owner', publicKey: 'test' }, revoked: [], people: [], departments: [], teams: [],
    units: [{ id: 'ops', label: 'Ops' }, { id: 'apps', label: 'Apps', parent: 'ops',
      team: { owner: 'lead', node: 'https://example.org', participants: { runner: 'bot' } } }],
    agents: [{ id: 'bot', label: 'Bot', unit: 'apps' }],
  },
}

const changes: OrgChange[] = [
  { kind: 'addTeam', id: 'art', label: 'Art' },
  { kind: 'addAgent', id: 'draft', label: 'Draft', unit: 'art', job: 'Draw' },
  { kind: 'addSeat', id: 'design', label: '絵', unit: 'art' },
  { kind: 'setHead', id: 'art', head: 'draft' },
  { kind: 'moveAgent', id: 'bot', unit: 'art' },
  { kind: 'moveTeam', id: 'apps' },
]

// These lines are literals. In particular, the first seat adds a whole list, while a new unit with a head is one entry.
export const lines = [
  'agents[bot].unit: "apps" → "art"',
  'agents[draft]: add {"id":"draft","job":"Draw","label":"Draft","unit":"art"}',
  'seats: add [{"id":"design","label":"絵","unit":"art"}]',
  'units[apps].parent: remove "ops"',
  'units[apps].team.participants: remove {"runner":"bot"}',
  'units[art]: add {"head":"draft","id":"art","label":"Art"}',
]
export const draft = draftOrg(base, changes, '2026-11-22T12:00:00Z')
