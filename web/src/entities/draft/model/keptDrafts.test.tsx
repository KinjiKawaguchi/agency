import { draftOf, withDraft, withoutDraft, type Drafts } from './drafts'
import { changeDrafts, keptDrafts, onDraftsChange } from './keptDrafts'

const KEY = 'agency.drafts.alice'
const put = (value: unknown): void => window.sessionStorage.setItem(KEY, JSON.stringify(value))
const write = (key: string, text: string, account = 'alice'): void => changeDrafts(account, (now) => withDraft(now, key, { text }))
const wordsOf = (key: string, account = 'alice'): string => draftOf(keptDrafts(account).drafts, key).text
const good = ['acme:app:r-1', { text: 'Go.', choice: 'yes' }]

beforeEach(() => window.sessionStorage.clear())
afterEach(() => vi.restoreAllMocks())

describe('the drafts of an account', () => {
  it('are its own: another account of the tab finds none of them, and changes none', () => {
    write('request', 'of alice')
    expect(keptDrafts('bob').drafts.size).toBe(0)
    write('request', 'of bob', 'bob')
    expect(wordsOf('request')).toBe('of alice')
    expect(wordsOf('request', 'bob')).toBe('of bob')
    changeDrafts('bob', (now) => withoutDraft(now, 'request'))
    expect(wordsOf('request')).toBe('of alice')
  })

  it('are not those that were kept with no word of whose they are, and these are kept no longer', () => {
    window.sessionStorage.setItem('agency.drafts', JSON.stringify([good]))
    expect(keptDrafts('alice').drafts.size).toBe(0)
    expect(window.sessionStorage.getItem('agency.drafts')).toBeNull()
  })

  it('are changed over what another field of the tab wrote since', () => {
    write('request', 'my comment')
    write('talk:acme:app:lead', 'is the build green')
    write('request', 'my comment, longer')
    expect(wordsOf('request')).toBe('my comment, longer')
    expect(wordsOf('talk:acme:app:lead')).toBe('is the build green')
    changeDrafts('alice', (now) => withoutDraft(now, 'request'))
    expect([...keptDrafts('alice').drafts.keys()]).toEqual(['talk:acme:app:lead'])
  })

  it('are read again where the store holds something else than was written here', () => {
    write('request', 'my comment')
    put([['request', { text: 'of a page before', choice: null }]])
    expect(wordsOf('request')).toBe('of a page before')
  })

  it('leave nothing in the store once the last one is gone', () => {
    write('request', 'my comment')
    expect(window.sessionStorage.getItem(KEY)).not.toBeNull()
    changeDrafts('alice', (now) => withoutDraft(now, 'request'))
    expect(window.sessionStorage.getItem(KEY)).toBeNull()
    expect(keptDrafts('alice').drafts.size).toBe(0)
  })

  it('are the same object until something changes, and every field is told when something does', () => {
    write('request', 'my comment')
    const before = keptDrafts('alice')
    expect(keptDrafts('alice')).toBe(before)
    const told = vi.fn()
    const stop = onDraftsChange(told)
    changeDrafts('alice', (now) => now)
    expect(told).not.toHaveBeenCalled()
    write('request', 'longer')
    expect(told).toHaveBeenCalledOnce()
    stop()
    write('request', 'longer still')
    expect(told).toHaveBeenCalledOnce()
  })
})

describe('a store that holds what cannot be read', () => {
  it.each<[string, string, string[], boolean]>([
    ['one entry that does not read', JSON.stringify([good, ['acme:app:r-2', { text: 5 }]]), ['acme:app:r-1'], true],
    ['entries of other forms', JSON.stringify([{ 0: 'k', 1: good[1] }, [5, good[1]], ['k'], ['ok', good[1]]]), ['ok'], true],
    ['text that is not JSON', '{"drafts": [oops', [], true],
    ['a value that is not a list', '{"not":"a list"}', [], true],
    ['null', 'null', [], true],
    ['entries that all read', JSON.stringify([good]), ['acme:app:r-1'], false],
    ['an empty list', '[]', [], false],
  ])('keeps the entries that read and says whether one does not: %s', (_name, raw, keys, isUnreadable) => {
    window.sessionStorage.setItem(KEY, raw)
    const kept = keptDrafts('alice')
    expect([...kept.drafts.keys()]).toEqual(keys)
    expect(kept.isUnreadable).toBe(isUnreadable)
    expect(window.sessionStorage.getItem(KEY)).toBe(raw)
  })

  it('is replaced by the first write that works, and by none that does not', () => {
    window.sessionStorage.setItem(KEY, 'null')
    const full = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('full') })
    write('request', 'my comment')
    expect(keptDrafts('alice')).toMatchObject({ isKept: false, isUnreadable: true })
    expect(window.sessionStorage.getItem(KEY)).toBe('null')
    full.mockRestore()
    write('request', 'longer')
    expect(keptDrafts('alice')).toMatchObject({ isKept: true, isUnreadable: false })
  })

  it('says nothing where nothing is stored, or the storage is blocked', () => {
    expect(keptDrafts('alice')).toMatchObject({ isKept: true, isUnreadable: false })
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new DOMException('Access is denied.', 'SecurityError') })
    expect(keptDrafts('alice')).toMatchObject({ drafts: new Map(), isUnreadable: false })
  })
})

it('keeps the drafts on the page while the store takes none, each account’s apart', () => {
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('full') })
  write('request', 'my comment', 'carol')
  write('talk:acme:app:lead', 'is the build green', 'carol')
  const { drafts, isKept }: { drafts: Drafts; isKept: boolean } = keptDrafts('carol')
  expect([...drafts.keys()]).toEqual(['request', 'talk:acme:app:lead'])
  expect(isKept).toBe(false)
  expect(keptDrafts('dave').drafts.size).toBe(0)
})

describe('one test after another, as a page that is loaded anew', () => {
  const refuse = () => vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new DOMException('The quota has been exceeded.', 'QuotaExceededError') })

  // Each of the two leaves behind what the other one must not find, whichever runs first.
  it.each(['first', 'second'])('has nothing of a draft that the store did not take (%s)', (words) => {
    expect(keptDrafts('alice')).toMatchObject({ isKept: true, drafts: new Map() })
    refuse()
    write('request', words)
    expect(keptDrafts('alice').isKept).toBe(false)
    expect(wordsOf('request')).toBe(words)
  })
})
