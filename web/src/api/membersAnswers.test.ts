import sample from '../../../testdata/client/org-members.json' with { type: 'json' }
import inUnits from '../../../testdata/client/org-members-in-units.json' with { type: 'json' }
import { readMembers } from './membersAnswers'
import { MalformedAnswer } from './malformedAnswer'

const dirty = (text: string): string => text.replaceAll('X', String.fromCodePoint(0x202e))

describe('reading the members answer', () => {
  it('reads the node’s own sample as it is', () => {
    expect(readMembers(sample)).toEqual(sample)
  })

  it('keeps the kind of client of a device as the node names it, one of a newer node too, and says none where the node says none', () => {
    const device = { id: 'd-1', label: 'Phone', keyKind: 'p256', addedAt: '2026-11-24T12:00:00Z' }
    const of = (given: object): unknown => readMembers({ ...sample, members: [{ ...sample.members[0], devices: [given] }] }).members[0]?.devices[0]
    expect(of({ ...device, client: 'watch' })).toEqual({ ...device, client: 'watch' })
    expect(of(device)).toEqual(device)
  })

  it('refuses the whole answer when whether a claim link can be made is not yes or no', () => {
    expect(() => readMembers({ ...sample, canInvite: 'yes' })).toThrow(MalformedAnswer)
    expect(readMembers({ ...sample, canInvite: undefined })).not.toHaveProperty('canInvite')
  })

  it('reads an org in units with its accounts that only host teams apart from the people, and refuses one that is not named', () => {
    expect(readMembers(inUnits)).toEqual(inUnits)
    expect(inUnits.nodes?.length).toBeGreaterThan(0)
    expect(() => readMembers({ ...inUnits, nodes: [{ id: 'host-node', label: 'Host' }] })).toThrow(MalformedAnswer)
  })

  it('makes what to ask a seat or an external party about printable, each topic of the list: a character that reorders a line is a mark', () => {
    const answer = readMembers({
      org: 'acme',
      members: [],
      seats: [{ id: 'dan', label: 'Dan', askAbout: [dirty('invoicesX'), 'plain'], answeredBy: [] }],
      externals: [{ id: 'erin', label: 'Erin', askAbout: [dirty('XcontractsX')], answeredBy: [] }],
    })
    expect(answer.seats[0]?.askAbout).toEqual(['invoices?', 'plain'])
    expect(answer.externals[0]?.askAbout).toEqual(['?contracts?'])
  })

  it.each([
    ['a topic that is not text', { askAbout: [7] }],
    ['a topic that is empty', { askAbout: [''] }],
    ['topics that are not a list', { askAbout: 'invoices' }],
  ])('refuses the whole answer with %s', (_name, party) => {
    expect(() => readMembers({ org: 'acme', members: [], seats: [{ id: 'dan', label: 'Dan', answeredBy: [], ...party }], externals: [] })).toThrow(MalformedAnswer)
  })
})
