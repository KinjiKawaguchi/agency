// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import type { Me } from '../api/clientApi'
import { parseChoice, shownOrgs, useOrgChoice, type OrgScreen } from './orgChoice'

const me = (account: string, orgs: readonly string[]): Me => ({
  account: { id: account, label: account, fingerprint: 'f' },
  orgs: orgs.map((id) => ({ id, label: id, isRoot: false, teams: [] })),
  funding: [],
}) as unknown as Me

const SCREENS: readonly OrgScreen[] = ['inbox', 'talk', 'history', 'members', 'org']

beforeEach(() => window.localStorage.clear())

describe('the orgs an account looks at', () => {
  it('chooses nothing from a value that is not a list of ids', () => {
    expect(parseChoice(null)).toEqual([])
    expect(parseChoice('not json')).toEqual([])
    expect(parseChoice('{"a":1}')).toEqual([])
    expect(parseChoice('["acme",3,null,"lab"]')).toEqual(['acme', 'lab'])
  })

  it('shows every org when none is chosen or the chosen ones are not the account’s, and the chosen ones otherwise', () => {
    const own = me('alice', ['acme', 'lab', 'shop'])
    expect(shownOrgs(own, [])).toEqual(['acme', 'lab', 'shop'])
    expect(shownOrgs(own, ['gone'])).toEqual(['acme', 'lab', 'shop'])
    expect(shownOrgs(own, ['shop', 'gone', 'acme'])).toEqual(['acme', 'shop'])
  })

  it('keeps the choice for the account and the screen, shares it with every view of that screen, and goes back to every org in one step', () => {
    const alice = me('alice', ['acme', 'lab'])
    const first = renderHook(() => useOrgChoice(alice, 'inbox'))
    const second = renderHook(() => useOrgChoice(alice, 'inbox'))
    expect(first.result.current.shown).toEqual(['acme', 'lab'])
    act(() => first.result.current.choose(['lab']))
    expect(first.result.current.chosen).toEqual(['lab'])
    expect(second.result.current.shown).toEqual(['lab'])
    expect(window.localStorage.getItem('agency.orgs.chosen.alice.inbox')).toBe('["lab"]')
    first.unmount()
    expect(renderHook(() => useOrgChoice(alice, 'inbox')).result.current.chosen).toEqual(['lab'])
    act(() => second.result.current.clear())
    expect(second.result.current.shown).toEqual(['acme', 'lab'])
    expect(window.localStorage.getItem('agency.orgs.chosen.alice.inbox')).toBeNull()
  })

  it('keeps a choice for each screen: narrowing one screen narrows no other, and going back to every org on one leaves the others as they are', () => {
    const alice = me('alice', ['acme', 'lab', 'shop'])
    const views = {
      inbox: renderHook(() => useOrgChoice(alice, 'inbox')),
      talk: renderHook(() => useOrgChoice(alice, 'talk')),
      history: renderHook(() => useOrgChoice(alice, 'history')),
      members: renderHook(() => useOrgChoice(alice, 'members')),
      org: renderHook(() => useOrgChoice(alice, 'org')),
    }
    act(() => views.inbox.result.current.choose(['lab']))
    for (const screen of SCREENS) expect(views[screen].result.current.shown).toEqual(screen === 'inbox' ? ['lab'] : ['acme', 'lab', 'shop'])
    act(() => views.talk.result.current.choose(['shop', 'acme']))
    expect(views.talk.result.current.shown).toEqual(['acme', 'shop'])
    expect(views.inbox.result.current.shown).toEqual(['lab'])
    for (const screen of ['history', 'members', 'org'] as const) expect(views[screen].result.current.chosen).toEqual([])
    act(() => views.talk.result.current.clear())
    expect(views.talk.result.current.shown).toEqual(['acme', 'lab', 'shop'])
    expect(views.inbox.result.current.shown).toEqual(['lab'])
    expect(Object.keys(window.localStorage)).toEqual(['agency.orgs.chosen.alice.inbox'])
  })

  it('keeps the choice of each screen apart in the page too, where the browser keeps nothing', () => {
    const alice = me('alice', ['acme', 'lab'])
    const refused = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('full') })
    const read = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('denied') })
    try {
      const inbox = renderHook(() => useOrgChoice(alice, 'inbox'))
      const talk = renderHook(() => useOrgChoice(alice, 'talk'))
      act(() => inbox.result.current.choose(['acme']))
      expect(inbox.result.current.chosen).toEqual(['acme'])
      expect(talk.result.current.chosen).toEqual([])
    } finally {
      refused.mockRestore()
      read.mockRestore()
    }
  })

  it('does not read the choice an earlier release kept for every screen', () => {
    window.localStorage.setItem('agency.orgs.chosen.alice', '["lab"]')
    for (const screen of SCREENS) expect(renderHook(() => useOrgChoice(me('alice', ['acme', 'lab']), screen)).result.current.shown).toEqual(['acme', 'lab'])
  })

  it('keeps one account’s choice apart from another’s, and drops an org the account has left without writing it away', () => {
    const before = renderHook(() => useOrgChoice(me('alice', ['acme', 'lab']), 'inbox'))
    act(() => before.result.current.choose(['lab']))
    expect(renderHook(() => useOrgChoice(me('bob', ['acme', 'lab']), 'inbox')).result.current.chosen).toEqual([])
    const left = renderHook(() => useOrgChoice(me('alice', ['acme']), 'inbox')).result.current
    expect(left.chosen).toEqual([])
    expect(left.shown).toEqual(['acme'])
    expect(window.localStorage.getItem('agency.orgs.chosen.alice.inbox')).toBe('["lab"]')
  })

  it('chooses nothing, and keeps nothing, while the account is not read', () => {
    const waiting = renderHook(() => useOrgChoice(undefined, 'inbox'))
    act(() => waiting.result.current.choose(['acme']))
    expect(waiting.result.current).toMatchObject({ chosen: [], shown: [] })
    expect(window.localStorage.length).toBe(0)
  })

  it('holds the choice until the page is closed where the browser keeps nothing', () => {
    const alice = me('alice', ['acme', 'lab'])
    const refused = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('full') })
    const read = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('denied') })
    try {
      const view = renderHook(() => useOrgChoice(alice, 'inbox'))
      act(() => view.result.current.choose(['acme']))
      expect(view.result.current.chosen).toEqual(['acme'])
    } finally {
      refused.mockRestore()
      read.mockRestore()
    }
  })
})
