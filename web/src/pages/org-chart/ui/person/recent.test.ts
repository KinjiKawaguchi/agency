import type { TaggedEvent } from '../../model/activity/stream'
import { RECENT_SHOWN, RECENT_WINDOW_MS, recentOf } from './recent'

const NOW = Date.parse('2026-11-24T12:00:00Z')
const at = (minutesAgo: number): string => new Date(NOW - minutesAgo * 60_000).toISOString()
const tag = (event: TaggedEvent['event']): TaggedEvent => ({ org: 'acme', team: 'app', event })
const names = new Map([['acme/app', 'lead']])
const none = new Set<string>()

describe('the recent events of a person', () => {
  it('are the messages they sent or were sent, what was added for them and the pull requests they opened or merged, by the runtime’s name', () => {
    const events = [
      tag({ id: 'm1', at: at(10), kind: 'message', from: 'lead', to: 'dev', summary: '' }),
      tag({ id: 'm2', at: at(20), kind: 'message', from: 'dev', to: 'lead', summary: '' }),
      tag({ id: 'm3', at: at(30), kind: 'message', from: 'dev', to: 'ops', summary: '' }),
      tag({ id: 'a1', at: at(40), kind: 'itemAdded', ref: 'R-1', title: 't', assignee: 'lead' }),
      tag({ id: 'a2', at: at(41), kind: 'itemAdded', ref: 'R-2', title: 't' }),
      tag({ id: 'p1', at: at(50), kind: 'prOpened', ref: 'R-1', title: 't', by: 'lead' }),
      tag({ id: 'p2', at: at(51), kind: 'prMerged', ref: 'R-1', title: 't', by: 'dev' }),
    ]
    expect(recentOf(events, names, none, NOW).map((one) => one.event.id)).toEqual(['m1', 'm2', 'a1', 'p1'])
  })

  it('include the moves of the tasks they hold, by the refs, and no other move', () => {
    const events = [
      tag({ id: 's1', at: at(5), kind: 'statusChanged', ref: 'R-1', title: 't', from: 'next', to: 'inProgress' }),
      tag({ id: 's2', at: at(6), kind: 'statusChanged', ref: 'R-9', title: 't', from: 'next', to: 'inProgress' }),
    ]
    expect(recentOf(events, names, new Set(['R-1']), NOW).map((one) => one.event.id)).toEqual(['s1'])
    expect(recentOf(events, names, none, NOW)).toEqual([])
  })

  it('are newest first, not older than six hours, and at most eight', () => {
    const many = Array.from({ length: 12 }, (_, index) => tag({ id: `m${index}`, at: at(index * 10), kind: 'message', from: 'lead', to: 'dev', summary: '' }))
    const old = tag({ id: 'old', at: at(RECENT_WINDOW_MS / 60_000 + 1), kind: 'message', from: 'lead', to: 'dev', summary: '' })
    const shown = recentOf([old, ...many], names, none, NOW)
    expect(shown).toHaveLength(RECENT_SHOWN)
    expect(shown.map((one) => one.event.id)).toEqual(['m0', 'm1', 'm2', 'm3', 'm4', 'm5', 'm6', 'm7'])
    expect(recentOf([old], names, none, NOW)).toEqual([])
  })

  it('are only those of the team that gives the name: the same name in another team is someone else', () => {
    const events = [
      { org: 'acme', team: 'app', event: { id: 'a', at: at(1), kind: 'message' as const, from: 'lead', to: 'dev', summary: '' } },
      { org: 'acme', team: 'site', event: { id: 'b', at: at(2), kind: 'message' as const, from: 'lead', to: 'dev', summary: '' } },
      { org: 'acme', team: 'site', event: { id: 'c', at: at(3), kind: 'prOpened' as const, ref: 'R-1', title: 't', by: 'lead' } },
    ]
    expect(recentOf(events, names, none, NOW).map((one) => one.event.id)).toEqual(['a'])
  })

  it('include the moves of the tasks they hold from a team that gives them no name', () => {
    const move = { org: 'acme', team: 'site', event: { id: 's', at: at(1), kind: 'statusChanged' as const, ref: 'R-1', title: 't', from: 'next' as const, to: 'inProgress' as const } }
    expect(recentOf([move], names, new Set(['R-1']), NOW).map((one) => one.event.id)).toEqual(['s'])
  })

  it('are none for a person with no runtime name', () => {
    const events = [tag({ id: 'm1', at: at(1), kind: 'message', from: 'lead', to: 'dev', summary: '' })]
    expect(recentOf(events, new Map(), none, NOW)).toEqual([])
  })
})
