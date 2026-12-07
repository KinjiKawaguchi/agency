import type { DeviceList } from '../api/clientApi'
import { labelOf, labelProblem, labelsApart, MAX_LABEL, renameChangeFor, renamePlanOf, stillOldIn } from './rename'

const device = (id: string, publicKey: string, label: string) => ({ id, label, publicKey, addedAt: '2026-11-20T09:00:00Z' })
const list = (orgs: ReadonlyArray<[string, ReadonlyArray<[string, string, string]>]>): DeviceList => ({
  orgs: orgs.map(([org, devices]) => ({ org, devices: devices.map(([id, key, label]) => device(id, key, label)) })),
  requests: [],
})

describe('what renaming a device means, org by org', () => {
  const both = list([
    ['acme', [['d-aaaa', 'KEY-A', 'Laptop'], ['d-bbbb', 'KEY-B', 'Browser']]],
    ['club', [['d-aaaa', 'KEY-A', 'Laptop'], ['d-bbbb', 'KEY-B', 'Browser']]],
  ])

  it('sends the rename to each org that lists the device, signed as this browser is listed there', () => {
    const plan = renamePlanOf(both, 'KEY-B', 'KEY-A', 'Kitchen tablet')
    expect(plan.orgs.map((one) => [one.org, one.deviceId, one.label, one.signerId])).toEqual([
      ['acme', 'd-bbbb', 'Browser', 'd-aaaa'],
      ['club', 'd-bbbb', 'Browser', 'd-aaaa'],
    ])
    expect(plan.signedIn.map((one) => one.org)).toEqual(['acme', 'club'])
    expect(plan.unsignedIn).toEqual([])
  })

  it('names the orgs where this browser is not added: they keep the old name', () => {
    const plan = renamePlanOf(
      list([
        ['acme', [['d-aaaa', 'KEY-A', 'Laptop'], ['d-bbbb', 'KEY-B', 'Browser']]],
        ['club', [['d-bbbb', 'KEY-B', 'Browser']]],
        ['lab', [['d-bbbb', 'KEY-B', 'Browser']]],
      ]),
      'KEY-B',
      'KEY-A',
      'Kitchen tablet',
    )
    expect(plan.signedIn.map((one) => one.org)).toEqual(['acme'])
    expect(plan.unsignedIn).toEqual(['club', 'lab'])
  })

  it('leaves out an org that already gives the new label, whether or not this browser can sign there', () => {
    const plan = renamePlanOf(
      list([
        ['acme', [['d-aaaa', 'KEY-A', 'Laptop'], ['d-bbbb', 'KEY-B', 'Kitchen tablet']]],
        ['club', [['d-bbbb', 'KEY-B', 'Kitchen tablet']]],
        ['lab', [['d-aaaa', 'KEY-A', 'Laptop'], ['d-bbbb', 'KEY-B', 'Browser']]],
      ]),
      'KEY-B',
      'KEY-A',
      'Kitchen tablet',
    )
    expect(plan.signedIn.map((one) => one.org)).toEqual(['lab'])
    expect(plan.unsignedIn).toEqual([])
    expect(plan.orgs.map((one) => one.org)).toEqual(['acme', 'club', 'lab'])
  })

  it('renames this browser’s own device too, signed by itself', () => {
    const plan = renamePlanOf(both, 'KEY-A', 'KEY-A', 'Desk laptop')
    expect(plan.signedIn.map((one) => [one.deviceId, one.signerId])).toEqual([['d-aaaa', 'd-aaaa'], ['d-aaaa', 'd-aaaa']])
  })

  it('finds the device by its key, and lists no org that does not hold it', () => {
    expect(renamePlanOf(both, 'KEY-NONE', 'KEY-A', 'Anything')).toEqual({ orgs: [], signedIn: [], unsignedIn: [] })
  })

  it('has nothing to send when every org gives the label already', () => {
    const plan = renamePlanOf(both, 'KEY-B', 'KEY-A', 'Browser')
    expect([plan.signedIn, plan.unsignedIn]).toEqual([[], []])
  })
})

describe('the labels the orgs give one device', () => {
  it('says nothing when the orgs agree', () => {
    const plan = renamePlanOf(list([['acme', [['d-b', 'KEY-B', 'Browser']]], ['club', [['d-b', 'KEY-B', 'Browser']]]]), 'KEY-B', 'KEY-B', 'x')
    expect(labelsApart(plan)).toEqual([])
  })

  it('names each label once with the orgs that give it, when they differ', () => {
    const plan = renamePlanOf(list([['acme', [['d-b', 'KEY-B', 'Kitchen']]], ['club', [['d-b', 'KEY-B', 'Browser']]], ['lab', [['d-b', 'KEY-B', 'Browser']]]]), 'KEY-B', 'KEY-B', 'x')
    expect(labelsApart(plan)).toEqual([
      { label: 'Kitchen', orgs: ['acme'] },
      { label: 'Browser', orgs: ['club', 'lab'] },
    ])
  })
})

describe('the label a person types', () => {
  it('is kept without the spaces around it', () => expect(labelOf('  Kitchen tablet \n')).toBe('Kitchen tablet'))

  it('is refused when empty, and when more than 80 characters, counted as the node counts them', () => {
    expect(labelProblem('')).toBe('empty')
    expect(labelProblem('a')).toBeUndefined()
    expect(labelProblem('a'.repeat(MAX_LABEL))).toBeUndefined()
    expect(labelProblem('a'.repeat(MAX_LABEL + 1))).toBe('long')
    // A character outside the basic plane is one character for the node (it counts characters, not bytes or UTF-16 units).
    expect(labelProblem('🚀'.repeat(MAX_LABEL))).toBeUndefined()
    expect(labelProblem('🚀'.repeat(MAX_LABEL + 1))).toBe('long')
  })
})

describe('the change that renames a device', () => {
  it('names the org, the account, the device by its id there, the new label and the time', () => {
    expect(renameChangeFor('acme', 'alice', 'd-bbbb', 'Kitchen tablet', new Date('2026-12-06T09:00:00Z'))).toEqual({
      org: 'acme',
      account: 'alice',
      op: 'rename',
      device: 'd-bbbb',
      label: 'Kitchen tablet',
      at: '2026-12-06T09:00:00Z',
    })
  })
})

describe('the orgs that still give the old name', () => {
  it('are those where the rename is held, where it failed and where this browser cannot sign, and not those where it was done', () => {
    expect(stillOldIn({ renamed: ['acme'], held: ['club'], failed: [{ org: 'lab', message: 'No.' }], notSigned: ['shop'] })).toEqual(['club', 'lab', 'shop'])
    expect(stillOldIn({ renamed: ['acme', 'club'], held: [], failed: [], notSigned: [] })).toEqual([])
  })
})
