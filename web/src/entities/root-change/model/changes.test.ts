import type { Me } from '@/api/clientApi'
import { rootChangesOf } from './changes'

const held = { id: 'c1', org: 'acme', kind: 'unitChange', member: 'alice', unit: 'web', what: 'change unit web', receivedAt: '2026-12-01T00:00:00Z', changes: ['remove agent scout'] }
const readOf = (change: object) => rootChangesOf({ rootChanges: [change] } as unknown as Me)[0]

describe('the lines of a held change', () => {
  it('come with their fields as the node gave them, and without where it gave none', () => {
    const changeDetails = [{ kind: 'removed', about: 'agent', id: 'scout', saysAll: true }]
    expect(readOf({ ...held, changeDetails })).toMatchObject({ changes: held.changes, changeDetails })
    expect(readOf(held)).not.toHaveProperty('changeDetails')
  })
})
