import fc from 'fast-check'
import { newOrgId, type OrgChange } from './index'
import type { OrgDefinition } from '@/api/clientApi'

const org: OrgDefinition = {
  org: 'acme', label: 'Acme', version: 2, prev: 'prior', shape: 2, at: '2026-11-28T12:00:00Z',
  root: { account: 'root', publicKey: 'sample' }, departments: [], teams: [], revoked: [],
  units: [{ id: 'app', label: 'App' }], retiredAgents: ['app-2'],
  people: [{ id: 'host', label: 'Host', account: 'host', department: null, role: 'member', kind: 'node' },
    { id: 'member', label: 'Member', account: 'root', department: null, role: 'member', formerly: ['app-3'] }],
  agents: [{ id: 'app-4', label: 'Build' }], seats: [{ id: 'app-5', label: 'Design' }],
  externals: [{ id: 'app-6', label: 'Partner', relays: ['member'] }],
}
const id = (label: string, changes: OrgChange[] = []) => newOrgId(org, changes, 'team', label, 0, new Set(['app-7']))

it('keeps ASCII letters and digits without guessing a reading for other scripts', () => {
  expect(id('Mobile app')).toBe('mobile-app')
  expect(id('  -アプリ Mobile  /  2 台 ')).toBe('mobile-2')
  expect(id('サポート')).toBe('team-0000')
  expect(newOrgId(org, [], 'agent', '整理', 35)).toBe('agent-000z')
  expect(newOrgId(org, [], 'place', '受付', 36)).toBe('place-0010')
  expect(id('A'.repeat(41))).toBe('a'.repeat(40))
})

it('uses all namespaces, earlier versions and the other additions to this draft', () => {
  expect(id('host')).toBe('host-2')
  const added: OrgChange = { kind: 'addTeam', id: id('App'), label: 'App' }
  expect(added.id).toBe('app-8')
  expect(id('App', [added])).toBe('app-9')
  const label = 'A'.repeat(60)
  expect(id(label, [{ kind: 'addTeam', label, id: id(label) }])).toBe('a'.repeat(38) + '-2')
})

it('always produces an id the node can read, including when truncation and a collision coincide', () => {
  fc.assert(fc.property(fc.string({ unit: 'grapheme', maxLength: 100 }), fc.nat(), (label, draw) => {
    const first = newOrgId(org, [], 'agent', label, draw)
    const second = newOrgId(org, [{ kind: 'addAgent', label, id: first, unit: 'app' }], 'agent', label, draw)
    expect(first).toMatch(/^[a-z0-9][a-z0-9-]{0,39}$/)
    expect(second).toMatch(/^[a-z0-9][a-z0-9-]{0,39}$/)
    expect(second).not.toBe(first)
  }))
})
