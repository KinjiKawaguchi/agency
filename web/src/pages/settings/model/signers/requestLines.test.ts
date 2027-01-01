import type { DeviceRequest } from '@/api/clientApi'
import { followed, NO_LINES, pressed, type RequestLines } from './requestLines'

/** The one named `key`, which asked at `minute`. */
const asks = (key: string, minute: number): DeviceRequest => ({ label: key, publicKey: key, deviceId: `d-${key}`, pairingCode: 'aaaa-bbbb-cccc', requestedAt: `2027-01-01T00:${String(minute).padStart(2, '0')}:00Z` })
const [old, middle, recent, latest] = [asks('old', 1), asks('middle', 2), asks('recent', 3), asks('latest', 4)]
/** The lines as they are read: a gone one in brackets. */
const read = ({ lines }: RequestLines): string => lines.map(({ request, isGone }) => (isGone ? `(${request.label})` : request.label)).join(' ')
const shown = (...requests: DeviceRequest[]): RequestLines => followed(NO_LINES, requests)

describe('what the page shows of the devices that ask', () => {
  it('is the whole card of one alone, with no list', () => {
    expect(shown(old)).toMatchObject({ isList: false, opened: 'old', kept: ['old'] })
  })

  it('is a list of several, the newest first and none open', () => {
    const now = shown(middle, latest, old)
    expect(now).toMatchObject({ isList: true, opened: undefined, kept: [] })
    expect(read(now)).toBe('latest middle old')
  })

  it('puts one whose time cannot be read at the end, and leaves two of one time as the node gave them', () => {
    const unread = { ...asks('unread', 9), requestedAt: 'soon' }
    expect(read(shown(unread, asks('first', 3), old, asks('second', 3)))).toBe('first second old unread')
  })

  it('opens one at a time, and closes the open one when it is pressed again', () => {
    const one = pressed(shown(old, middle), 'old')
    expect(one.opened).toBe('old')
    const other = pressed(one, 'middle')
    expect(other).toMatchObject({ opened: 'middle', kept: ['old', 'middle'] })
    expect(pressed(other, 'middle')).toMatchObject({ opened: undefined, kept: ['old', 'middle'] })
  })

  it('keeps one card of each that was opened, until its request goes', () => {
    const now = pressed(pressed(pressed(shown(old, middle, recent), 'old'), 'middle'), 'old')
    expect(now.kept).toEqual(['old', 'middle'])
    expect(followed(now, [old, recent]).kept).toEqual(['old'])
  })

  it('stays a list, with the last line closed, once it was one', () => {
    const now = followed(pressed(shown(old, middle), 'middle'), [old])
    expect(now).toMatchObject({ isList: true, opened: undefined })
    expect(read(now)).toBe('old')
  })

  it('is a closed line where the one that stood alone goes as another one comes, with no card of it', () => {
    const now = followed(shown(old), [recent])
    expect(now).toMatchObject({ isList: true, opened: undefined, kept: [] })
    expect(read(now)).toBe('recent')
    expect(followed(now, [recent])).toMatchObject({ isList: true, opened: undefined, kept: [] })
  })

  it('stays the whole card of one alone while that one waits', () => {
    expect(followed(shown(old), [old])).toMatchObject({ isList: false, opened: 'old' })
  })

  it('begins anew after nobody waited', () => {
    expect(followed(followed(shown(old), []), [recent])).toMatchObject({ isList: false, opened: 'recent' })
    expect(followed(followed(shown(old, middle), []), [recent])).toMatchObject({ isList: false, opened: 'recent' })
  })

  it('becomes a list when a second one asks, with the card that stood there still open', () => {
    const now = followed(shown(latest), [old, latest])
    expect(now).toMatchObject({ isList: true, opened: 'latest', kept: ['latest'] })
    expect(read(now)).toBe('latest old')
  })

  it('opens none of the new ones where the card that stood alone goes as they come', () => {
    expect(followed(shown(latest), [old, middle])).toMatchObject({ isList: true, opened: undefined })
  })
})

describe('the lines while one is open', () => {
  it('stay where they are: new ones come under them, the newest of these first, and one that goes leaves its line', () => {
    const open = pressed(shown(old, recent), 'old')
    const more = followed(open, [latest, old, recent, middle])
    expect(read(more)).toBe('recent old latest middle')
    const less = followed(more, [latest, old, middle])
    expect(read(less)).toBe('(recent) old latest middle')
    expect(less.opened).toBe('old')
    expect(read(followed(less, [latest, old, middle, recent]))).toBe('recent old latest middle')
  })

  it('say what is known of each now', () => {
    const open = pressed(shown(old, recent), 'old')
    expect(read(followed(open, [{ ...old, label: 'renamed' }, recent]))).toBe('recent renamed')
  })

  it('are in their order again, without the gone ones, when it is closed', () => {
    const now = followed(pressed(shown(old, recent), 'old'), [old, latest])
    expect(read(now)).toBe('(recent) old latest')
    expect(read(pressed(now, 'old'))).toBe('latest old')
  })

  it('do not open one that is gone, or that was never there', () => {
    const now = followed(pressed(shown(old, recent), 'old'), [old])
    expect(pressed(now, 'recent')).toBe(now)
    expect(pressed(now, 'nobody')).toBe(now)
  })
})

describe('where the keyboard goes when the open one goes', () => {
  it('is the next line, or the one before where it was the last', () => {
    const all = shown(old, middle, recent)
    expect(followed(pressed(all, 'middle'), [old, recent]).went).toEqual({ key: 'middle', next: 'old' })
    expect(followed(pressed(all, 'old'), [middle, recent]).went).toEqual({ key: 'old', next: 'middle' })
  })

  it('passes a line whose request went too', () => {
    expect(followed(pressed(shown(old, middle, recent), 'recent'), [old]).went).toEqual({ key: 'recent', next: 'old' })
  })

  it('is no line where none is left, or where the one that went was not open', () => {
    expect(followed(pressed(shown(old, middle), 'old'), []).went).toEqual({ key: 'old', next: undefined })
    expect(followed(pressed(shown(old, middle), 'old'), [old]).went).toBeUndefined()
  })

  it('is said until the next press, and not of one that asks anew', () => {
    const gone = followed(pressed(shown(old, middle, recent), 'middle'), [old, recent])
    expect(followed(gone, [old, recent, latest]).went).toEqual({ key: 'middle', next: 'old' })
    expect(pressed(gone, 'old').went).toBeUndefined()
    const anew = followed(gone, [old, middle, recent])
    expect(anew.went).toBeUndefined()
    expect(anew.opened).toBeUndefined()
  })
})
