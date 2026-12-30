import type { Me } from '@/api/clientApi'
import type { TeamRequest } from '@/api/teamview'
import { sampleTeamView } from '@/api/teamview'
import { teamOf } from '@/test/views'
import { haystackOf, hitOf, isNarrowed, matchesRequest, matchesSign, NO_CONDITIONS, piecesOf, sortedEntries, type Conditions } from './conditions'
import { requestEntryOf, signEntryOf, type RequestEntry } from './entries'
import { openItems } from '@/entities/request'
import { seenAfter, unreadOf } from '../ui/list/seen'

const me = { orgs: [{ id: 'acme', label: 'Acme', teams: [] }] } as unknown as Me
const entries = (requests?: (list: readonly TeamRequest[]) => TeamRequest[]): RequestEntry[] => {
  const view = requests === undefined ? sampleTeamView : { ...sampleTeamView, requests: requests(sampleTeamView.requests) }
  return openItems([teamOf(view)]).map((item) => requestEntryOf(me, item))
}
const titled = (list: readonly RequestEntry[]): string[] => list.map((entry) => entry.item.request.title)
const only = (change: Partial<Conditions>): Conditions => ({ ...NO_CONDITIONS, ...change })
const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

describe('what the inbox sorts a request into', () => {
  it('has every request as one kind, with options or without, whatever its kind on the wire, a kind it does not know included', () => {
    const all = entries((list) => [...list, { ...(list[0] as TeamRequest), id: 'r-new', kind: 'somethingNew' as never, title: 'A kind from a newer node', options: [] }])
    expect(all.map((entry) => entry.kind)).toEqual(['request', 'request', 'request', 'request'])
    const shown = all.filter((entry) => matchesRequest(entry, only({ kind: 'request' })))
    expect(titled(shown)).toEqual(expect.arrayContaining([PROPOSAL, PENDING, QUESTION, 'A kind from a newer node']))
    expect(new Set(shown.map((entry) => entry.item.request.options.length > 0))).toEqual(new Set([true, false]))
  })
})

describe('what narrows the inbox', () => {
  it('searches the title, the first explanation, the options, the place, whoever raised it and every post of the thread, whatever the case', () => {
    const [first] = entries((list) => list.map((request) => (request.title === PROPOSAL ? { ...request, thread: [{ from: 'lead', text: 'Mind the Budget line', at: '2026-11-24T12:00:00Z' }] } : request)))
    expect(haystackOf(first as RequestEntry)).toContain('budget line')
    const all = entries()
    for (const word of ['frontend agent', 'acme', 'app', 'lead']) expect(all.some((entry) => matchesRequest(entry, only({ query: word.toUpperCase() }))), word).toBe(true)
    expect(all.some((entry) => matchesRequest(entry, only({ query: 'no such thing anywhere' })))).toBe(false)
    expect(matchesRequest(all[0] as RequestEntry, only({ query: '   ' }))).toBe(true)
  })

  it('takes a kind, the places (an org, or one of its teams) and the people who raised requests, and all of them together', () => {
    const all = entries()
    expect(all.filter((entry) => matchesRequest(entry, only({ kind: 'request' })))).toHaveLength(3)
    expect(all.filter((entry) => matchesRequest(entry, only({ kind: 'sign' })))).toHaveLength(0)
    expect(all.filter((entry) => matchesRequest(entry, only({ places: ['acme'] })))).toHaveLength(3)
    expect(all.filter((entry) => matchesRequest(entry, only({ places: ['acme/app'] })))).toHaveLength(3)
    expect(all.filter((entry) => matchesRequest(entry, only({ places: ['acme/site'] })))).toHaveLength(0)
    expect(all.filter((entry) => matchesRequest(entry, only({ places: ['other'] })))).toHaveLength(0)
    const raisedBy = all[0]?.raisedBy ?? ''
    expect(all.some((entry) => matchesRequest(entry, only({ froms: [{ org: 'acme', team: 'app', name: raisedBy }] })))).toBe(true)
    expect(all.filter((entry) => matchesRequest(entry, only({ froms: [{ org: 'acme', team: 'app', name: 'nobody' }] })))).toHaveLength(0)
    expect(all.filter((entry) => matchesRequest(entry, only({ kind: 'request', places: ['acme'], query: 'database' })))).toHaveLength(1)
    expect(all.filter((entry) => matchesRequest(entry, only({ kind: 'request', places: ['acme'], query: 'no such thing' })))).toHaveLength(0)
  })

  it('matches requests by the team key and never by the filter tree’s branch ID alone', () => {
    const all = entries()
    expect(all.filter((entry) => matchesRequest(entry, only({ places: ['acme/app'] })))).toEqual(all)
    expect(all.some((entry) => matchesRequest(entry, only({ places: [JSON.stringify(['acme', 'app'])] })))).toBe(false)
  })

  describe('by more than one line of the filter lists what any of them covers', () => {
    const raised = (org: string, team: string, raisedBy: string): RequestEntry => ({ ...(entries()[0] as RequestEntry), org, team, raisedBy })
    const all = [raised('acme', 'app', 'Bob'), raised('acme', 'app', 'Carol'), raised('acme', 'kitchen', 'Bob'), raised('acme', 'kitchen', 'Carol'), raised('lab', 'app', 'Bob')]
    const bobOf = (org: string, team: string) => ({ org, team, name: 'Bob' })
    const left = (change: Partial<Conditions>) => all.filter((entry) => matchesRequest(entry, only(change))).map((entry) => `${entry.org}/${entry.team} ${entry.raisedBy}`)

    it('a team and a person of another team', () => {
      expect(left({ places: ['acme/app'], froms: [bobOf('acme', 'kitchen')] })).toEqual(['acme/app Bob', 'acme/app Carol', 'acme/kitchen Bob'])
    })

    it('a person of one team alone, though the name is in other teams and orgs too', () => {
      expect(left({ froms: [bobOf('acme', 'kitchen')] })).toEqual(['acme/kitchen Bob'])
      expect(left({ froms: [bobOf('acme', 'kitchen'), bobOf('lab', 'app')] })).toEqual(['acme/kitchen Bob', 'lab/app Bob'])
    })

    it('an org and a team or a person of it: the whole org', () => {
      const whole = ['acme/app Bob', 'acme/app Carol', 'acme/kitchen Bob', 'acme/kitchen Carol']
      expect(left({ places: ['acme', 'acme/app'] })).toEqual(whole)
      expect(left({ places: ['acme'], froms: [bobOf('acme', 'app')] })).toEqual(whole)
    })
  })

  it('leaves a change that waits for a signature out when a person who raised a request is asked for, and takes the org, the kind and the words of it', () => {
    const sign = signEntryOf(me, { id: 'c1', org: 'acme', receivedAt: '2026-11-24T10:00:00Z' })
    const words = 'add member carol'
    expect(matchesSign(sign, words, NO_CONDITIONS)).toBe(true)
    expect(matchesSign(sign, words, only({ froms: [{ org: 'acme', team: 'app', name: 'Lead' }] }))).toBe(false)
    expect(matchesSign(sign, words, only({ places: ['acme/app'], froms: [{ org: 'acme', team: 'app', name: 'Lead' }] }))).toBe(false)
    expect(matchesSign(sign, words, only({ places: ['acme'], froms: [{ org: 'acme', team: 'app', name: 'Lead' }] }))).toBe(true)
    expect(matchesSign(sign, words, only({ kind: 'request' }))).toBe(false)
    expect(matchesSign(sign, words, only({ kind: 'sign' }))).toBe(true)
    expect(matchesSign(sign, words, only({ places: ['other'] }))).toBe(false)
    expect(matchesSign(sign, words, only({ places: ['acme'] }))).toBe(true)
    expect(matchesSign(sign, words, only({ places: ['acme/app'] }))).toBe(false)
    expect(matchesSign(sign, words, only({ query: 'CAROL' }))).toBe(true)
    expect(matchesSign(sign, words, only({ query: 'dave' }))).toBe(false)
  })

  it('narrows by words, places, people or a kind, and not by the order', () => {
    expect(isNarrowed(NO_CONDITIONS)).toBe(false)
    expect(isNarrowed(only({ sort: 'waiting' }))).toBe(false)
    for (const change of [{ query: 'x' }, { places: ['acme'] }, { froms: [{ org: 'acme', team: 'app', name: 'Lead' }] }, { kind: 'request' as const }]) expect(isNarrowed(only(change)), JSON.stringify(change)).toBe(true)
    expect(isNarrowed(only({ query: '  ' }))).toBe(false)
  })
})

describe('the order of the cards', () => {
  it('is the newest post first, or the request that stops the most members first (the newest among equals)', () => {
    const all = entries()
    const order = (sort: 'recent' | 'waiting') => sortedEntries(all, sort).map((entry) => entry.lastAt)
    expect(order('recent')).toEqual(order('recent').toSorted().toReversed())
    const [a, b] = all
    const waiting = sortedEntries([{ ...(a as RequestEntry), waiting: 0, lastAt: '2026-11-25T00:00:00Z' }, { ...(b as RequestEntry), waiting: 2, lastAt: '2026-11-24T00:00:00Z' }], 'waiting')
    expect(waiting.map((entry) => entry.waiting)).toEqual([2, 0])
    const recent = sortedEntries([{ ...(a as RequestEntry), waiting: 0, lastAt: '2026-11-25T00:00:00Z' }, { ...(b as RequestEntry), waiting: 2, lastAt: '2026-11-24T00:00:00Z' }], 'recent')
    expect(recent.map((entry) => entry.waiting)).toEqual([0, 2])
  })

  it('orders by the moment, as the menu does: a part of a second counts, and a time that cannot be read is last', () => {
    const [one] = entries()
    const times = ['x', '2026-11-25T00:00:00Z', '2026-11-25T00:00:00.5Z', '2026-11-26T00:00:00Z']
    expect(sortedEntries(times.map((lastAt) => ({ ...(one as RequestEntry), lastAt })), 'oldest').map((entry) => entry.lastAt)).toEqual([...times.slice(1), 'x'])
    expect(sortedEntries(times.map((lastAt) => ({ ...(one as RequestEntry), lastAt })), 'recent').map((entry) => entry.lastAt)).toEqual(['2026-11-26T00:00:00Z', '2026-11-25T00:00:00.5Z', '2026-11-25T00:00:00Z', 'x'])
  })
})

describe('the words that were searched, in what is drawn', () => {
  it('cuts a text into what matches (whatever the case) and the rest, and has no match for no words', () => {
    expect(piecesOf('Sampling rate, SAMPLING', 'sampling')).toEqual([
      { text: 'Sampling', isMatch: true },
      { text: ' rate, ', isMatch: false },
      { text: 'SAMPLING', isMatch: true },
    ])
    expect(piecesOf('abc', '  ')).toEqual([{ text: 'abc', isMatch: false }])
    expect(piecesOf('abc', 'z')).toEqual([{ text: 'abc', isMatch: false }])
  })

  it('says where else a word was found when the title has none of it: the first explanation, the document, then the options, after the posts', () => {
    const [first] = entries((list) => list.map((request) => (request.title === PROPOSAL ? { ...request, context: 'Intro.\nAlpha line', document: '# Beta document', options: [{ key: 'a', text: 'Gamma option', isRecommended: false, detail: 'delta detail' }] } : request)))
    const at = (word: string) => hitOf(first as RequestEntry, word, () => '')
    expect(at('alpha')).toMatchObject({ source: 'explanation', who: undefined, text: 'Intro. Alpha line', isCutBefore: false, isCutAfter: false })
    expect(at('intro')).toMatchObject({ source: 'explanation', who: undefined, text: 'Intro. Alpha line' })
    expect(at('beta')).toMatchObject({ source: 'document' })
    expect(at('gamma')).toMatchObject({ source: 'option', text: 'Gamma option' })
    expect(at('delta')).toMatchObject({ source: 'option', text: 'delta detail' })
    expect(at('frontend')).toBeUndefined()
  })

  it('shows where a word was found in a post when the title has none of it, newest post first, with the ends it was cut at', () => {
    const long = `${'x'.repeat(40)} needle ${'y'.repeat(80)}`
    const [first] = entries((list) => list.map((request) => (request.title === PROPOSAL ? { ...request, thread: [{ from: 'lead', text: 'an older needle here', at: '2026-11-24T12:00:00Z' }, { from: 'owner', text: long, at: '2026-11-24T13:00:00Z' }] } : request)))
    const hit = hitOf(first as RequestEntry, 'Needle', (name) => `<${name}>`)
    expect(hit).toMatchObject({ who: '<owner>', isCutBefore: true, isCutAfter: true })
    expect(hit?.text).toContain('needle')
    expect(hit?.text.length).toBeLessThanOrEqual(56)
    expect(hitOf(first as RequestEntry, 'frontend', () => '')).toBeUndefined()
    expect(hitOf(first as RequestEntry, '', () => '')).toBeUndefined()
    expect(hitOf(first as RequestEntry, 'zzz', () => '')).toBeUndefined()
  })
})

describe('what the viewer has read of a request', () => {
  const [entry] = entries((list) => list.map((request) => (request.title === PROPOSAL ? { ...request, thread: [{ from: 'lead', text: 'one', at: '2026-11-24T12:00:00Z' }, { from: 'owner', by: 'alice', text: 'mine', at: '2026-11-24T12:10:00Z' }, { from: 'lead', text: 'two', at: '2026-11-24T12:20:00Z' }] } : request)))
  const request = entry as RequestEntry

  it('counts the team’s replies after the ones read, and none for a request not met before', () => {
    expect(unreadOf(request, {})).toBe(0)
    expect(unreadOf(request, { [request.key]: 0 })).toBe(2)
    expect(unreadOf(request, { [request.key]: 1 })).toBe(1)
    expect(unreadOf(request, { [request.key]: 3 })).toBe(0)
  })

  it('only reads the opened request and returns the same record when nothing changed', () => {
    expect(seenAfter({}, [request], undefined)).toEqual({})
    const met = seenAfter({}, [request], request.key)
    expect(met).toEqual({ [request.key]: 3 })
    expect(seenAfter(met, [request], undefined)).toBe(met)
    expect(seenAfter({ [request.key]: 1 }, [request], undefined)).toEqual({ [request.key]: 1 })
    expect(seenAfter({ [request.key]: 1 }, [request], request.key)).toEqual({ [request.key]: 3 })
  })
})
