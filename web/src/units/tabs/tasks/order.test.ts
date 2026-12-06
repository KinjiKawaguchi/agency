import sample from '../../../../../testdata/client/tickets.json' with { type: 'json' }
import { readTickets, type ShownTicket } from '../../../api/ticketsAnswers'
import { epicsOf, grouped, isFinished, looseOf, progressOf, sourceOf, splitDone, splitFinished, type Placed } from './order'

const answer = readTickets(sample)
const ticket = (ref: string, extra: Partial<ShownTicket> = {}): Placed<ShownTicket> => ({ team: 'app', item: { ref, title: ref, status: 'next', pullRequests: [], ...extra } })

describe('the order of the screen of all the work', () => {
  it('groups by effective priority, Highest first, an unknown word before none, and leaves out empty groups', () => {
    const items = [
      ticket('a', { effectivePriority: 'low' }),
      ticket('b'),
      ticket('c', { effectivePriority: 'highest' }),
      ticket('d', { effectivePriority: 'unknown' }),
      ticket('e', { effectivePriority: 'deferred' }),
      ticket('f', { effectivePriority: 'highest' }),
      ticket('g', { effectivePriority: 'high' }),
      ticket('h', { effectivePriority: 'medium' }),
    ]
    expect(grouped(items).map((group) => [group.priority, group.items.map(({ item }) => item.ref)])).toEqual([
      ['highest', ['c', 'f']],
      ['high', ['g']],
      ['medium', ['h']],
      ['low', ['a']],
      ['deferred', ['e']],
      ['unknown', ['d']],
      ['none', ['b']],
    ])
  })

  it('groups by the effective priority, never by the own one, which the runtime has already applied', () => {
    const child = ticket('a', { priority: 'low', effectivePriority: 'high' })
    expect(grouped([child]).map((group) => group.priority)).toEqual(['high'])
  })

  it('takes every epic and every ticket in no epic of every team, in the order the node gave', () => {
    expect(epicsOf(answer).map(({ team, item }) => `${team}:${item.ref}`)).toEqual(['app:app#10'])
    expect(looseOf(answer).map(({ item }) => item.ref)).toEqual(['app#20', 'app#21'])
  })

  it('counts how far an epic is from its children that are done', () => {
    const epic = epicsOf(answer)[0]?.item
    expect(epic === undefined ? undefined : progressOf(epic)).toEqual({ done: 1, total: 3 })
  })

  it('says where a ticket’s place comes from: its own priority, its epic’s, or nowhere', () => {
    expect(sourceOf(ticket('a', { priority: 'low', effectivePriority: 'low' }).item)).toBe('own')
    expect(sourceOf(ticket('a', { effectivePriority: 'high' }).item)).toBe('epic')
    expect(sourceOf(ticket('a').item)).toBe('none')
  })

  it('folds an epic only when it and every child are done, so open work is never hidden', () => {
    const epic = (status: ShownTicket['status'], children: ShownTicket['status'][]) => ({
      ref: 'app#1', title: 'e', status, pullRequests: [], children: children.map((one, index) => ({ ref: `app#${index + 2}`, title: 'c', status: one, pullRequests: [] })),
    })
    expect(isFinished(epic('done', ['done', 'done']))).toBe(true)
    expect(isFinished(epic('done', []))).toBe(true)
    expect(isFinished(epic('done', ['done', 'inProgress']))).toBe(false)
    expect(isFinished(epic('inProgress', ['done']))).toBe(false)
    const split = splitFinished([{ team: 'app', item: epic('done', ['done']) }, { team: 'app', item: epic('done', ['next']) }])
    expect([split.open.length, split.finished.length]).toEqual([1, 1])
  })

  it('splits tickets into those with work and those done, in the order given, and counts a status it does not know as open', () => {
    const items = [ticket('a', { status: 'done' }), ticket('b', { status: 'inProgress' }), ticket('c', { status: 'unknown' }), ticket('d', { status: 'done' }), ticket('e', { status: 'release' })]
    const split = splitDone(items)
    expect(split.open.map(({ item }) => item.ref)).toEqual(['b', 'c', 'e'])
    expect(split.done.map(({ item }) => item.ref)).toEqual(['a', 'd'])
  })
})
