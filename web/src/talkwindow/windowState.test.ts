import { FIRST, closed, docked, floated, isSamePlace, minimized, moved, opened, parseState, reopened, resized, serializeState, type WindowState } from './windowState'

const LEAD = { org: 'acme', team: 'app', talkWith: 'lead' }
const OTHER = { org: 'acme', team: 'web', talkWith: 'designer' }

describe('the window of a device that has not used it', () => {
  it('is closed, keeps no conversation and no place, and floats', () => {
    expect(FIRST).toEqual({ layout: 'floating', presence: 'closed', place: null, position: null, size: null })
  })
})

describe('what a step does to the window', () => {
  it('opens the conversation of a place whatever the window was doing, and keeps how it is shown', () => {
    const was: WindowState = { layout: 'docked', presence: 'minimized', place: LEAD, position: { right: 40, bottom: 90 }, size: null }
    expect(opened(was, OTHER)).toEqual({ ...was, presence: 'open', place: OTHER })
    expect(opened(FIRST, LEAD)).toEqual({ ...FIRST, presence: 'open', place: LEAD })
  })

  it('opens again as it was: the conversation, the layout and the place it was moved to', () => {
    const was: WindowState = { layout: 'docked', presence: 'minimized', place: LEAD, position: { right: 40, bottom: 90 }, size: null }
    expect(reopened(was)).toEqual({ ...was, presence: 'open' })
    expect(reopened({ ...was, presence: 'closed' })).toEqual({ ...was, presence: 'open' })
  })

  it('minimizes and closes without forgetting the conversation, the layout or the place', () => {
    const open: WindowState = { layout: 'floating', presence: 'open', place: LEAD, position: { right: 40, bottom: 90 }, size: null }
    expect(minimized(open)).toEqual({ ...open, presence: 'minimized' })
    expect(closed(open)).toEqual({ ...open, presence: 'closed' })
  })

  it('docks and floats without changing whether it is open, and moving keeps the layout', () => {
    const open: WindowState = { layout: 'floating', presence: 'open', place: LEAD, position: null, size: null }
    expect(docked(open).layout).toBe('docked')
    expect(floated(docked(open))).toEqual(open)
    expect(moved(docked(open), { right: 5, bottom: 6 })).toEqual({ ...docked(open), position: { right: 5, bottom: 6 } })
  })

  it('is made bigger or smaller with the place an edge moved it to, and keeps the layout and whether it is open', () => {
    const open: WindowState = { layout: 'floating', presence: 'open', place: LEAD, position: { right: 40, bottom: 90 }, size: null }
    expect(resized(open, { right: 10, bottom: 90 }, { width: 400, height: 500 })).toEqual({ ...open, position: { right: 10, bottom: 90 }, size: { width: 400, height: 500 } })
    expect(minimized(resized(open, { right: 10, bottom: 90 }, { width: 400, height: 500 })).size).toEqual({ width: 400, height: 500 })
  })

  it('names two places the same only when org, team and target are the same', () => {
    expect(isSamePlace(LEAD, { ...LEAD })).toBe(true)
    expect(isSamePlace(LEAD, { ...LEAD, team: 'web' })).toBe(false)
    expect(isSamePlace(LEAD, { ...LEAD, org: 'zed' })).toBe(false)
    expect(isSamePlace(LEAD, { ...LEAD, talkWith: 'swe-1' })).toBe(false)
    expect(isSamePlace(LEAD, null)).toBe(false)
    expect(isSamePlace(null, null)).toBe(true)
  })
})

describe('what is kept on the device', () => {
  it('comes back as it was kept', () => {
    const kept: WindowState = { layout: 'docked', presence: 'minimized', place: LEAD, position: { right: 12.5, bottom: 0 }, size: { width: 420.5, height: 300 } }
    expect(parseState(serializeState(kept))).toEqual(kept)
  })

  it('is the closed window where nothing was kept, or what was kept is not a window’s state', () => {
    for (const raw of [null, '', 'not json', '3', 'null', '"open"', '[]']) expect(parseState(raw), String(raw)).toEqual(FIRST)
  })

  it('reads a word it does not know as the closed, floating window, and drops a place or a position that is not whole', () => {
    expect(parseState(JSON.stringify({ layout: 'sideways', presence: 'hidden', place: { org: 'acme', team: 'app' }, position: { right: -1, bottom: 5 } }))).toEqual(FIRST)
    expect(parseState(JSON.stringify({ layout: 'docked', presence: 'open', place: { org: 'acme', team: '', talkWith: 'lead' }, position: { right: 1, bottom: 'x' } }))).toEqual({ ...FIRST, layout: 'docked', presence: 'open' })
    expect(parseState(JSON.stringify({ presence: 'open', position: { right: Number.POSITIVE_INFINITY, bottom: 1 } })).position).toBeNull()
    for (const size of [{ width: 0, height: 300 }, { width: 300, height: -1 }, { width: '300', height: 300 }, { width: 300 }, 'big', null]) expect(parseState(JSON.stringify({ presence: 'open', size })).size, JSON.stringify(size)).toBeNull()
  })

  it('keeps only what it knows of what was kept', () => {
    const parsed = parseState(JSON.stringify({ layout: 'floating', presence: 'open', place: { ...LEAD, secret: 'x' }, position: { right: 1, bottom: 2, extra: 3 }, size: { width: 300, height: 400, depth: 1 }, other: true }))
    expect(parsed).toEqual({ layout: 'floating', presence: 'open', place: LEAD, position: { right: 1, bottom: 2 }, size: { width: 300, height: 400 } })
  })
})
