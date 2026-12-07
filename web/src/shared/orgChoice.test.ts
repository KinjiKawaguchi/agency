// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import type { Me } from '../api/clientApi'
import { parseChoice, shownOrgs, useOrgChoice } from './orgChoice'

const me = (account: string, orgs: readonly string[]): Me => ({
  account: { id: account, label: account, fingerprint: 'f' },
  orgs: orgs.map((id) => ({ id, label: id, isRoot: false, teams: [] })),
  funding: [],
}) as unknown as Me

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

  it('keeps the choice for the account, for every screen that reads it, and goes back to every org in one step', () => {
    const alice = me('alice', ['acme', 'lab'])
    const first = renderHook(() => useOrgChoice(alice))
    const second = renderHook(() => useOrgChoice(alice))
    expect(first.result.current.shown).toEqual(['acme', 'lab'])
    act(() => first.result.current.choose(['lab']))
    expect(first.result.current.chosen).toEqual(['lab'])
    expect(second.result.current.shown).toEqual(['lab'])
    expect(window.localStorage.getItem('agency.orgs.chosen.alice')).toBe('["lab"]')
    first.unmount()
    expect(renderHook(() => useOrgChoice(alice)).result.current.chosen).toEqual(['lab'])
    act(() => second.result.current.clear())
    expect(second.result.current.shown).toEqual(['acme', 'lab'])
    expect(window.localStorage.getItem('agency.orgs.chosen.alice')).toBeNull()
  })

  it('keeps one account’s choice apart from another’s, and drops an org the account has left without writing it away', () => {
    const before = renderHook(() => useOrgChoice(me('alice', ['acme', 'lab'])))
    act(() => before.result.current.choose(['lab']))
    expect(renderHook(() => useOrgChoice(me('bob', ['acme', 'lab']))).result.current.chosen).toEqual([])
    const left = renderHook(() => useOrgChoice(me('alice', ['acme']))).result.current
    expect(left.chosen).toEqual([])
    expect(left.shown).toEqual(['acme'])
    expect(window.localStorage.getItem('agency.orgs.chosen.alice')).toBe('["lab"]')
  })

  it('chooses nothing, and keeps nothing, while the account is not read', () => {
    const waiting = renderHook(() => useOrgChoice(undefined))
    act(() => waiting.result.current.choose(['acme']))
    expect(waiting.result.current).toMatchObject({ chosen: [], shown: [] })
    expect(window.localStorage.length).toBe(0)
  })

  it('holds the choice until the page is closed where the browser keeps nothing', () => {
    const alice = me('alice', ['acme', 'lab'])
    const refused = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('full') })
    const read = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('denied') })
    try {
      const view = renderHook(() => useOrgChoice(alice))
      act(() => view.result.current.choose(['acme']))
      expect(view.result.current.chosen).toEqual(['acme'])
    } finally {
      refused.mockRestore()
      read.mockRestore()
    }
  })
})
