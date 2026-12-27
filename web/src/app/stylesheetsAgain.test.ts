// @vitest-environment jsdom
import { stylesheetsAgain } from './stylesheetsAgain'

const ARRIVED = { cssRules: [{}] }
/** What Chromium gives for a stylesheet that never came. */
const UNREADABLE = {
  get cssRules(): never {
    throw new DOMException('Cannot access rules', 'SecurityError')
  },
}
/** A stylesheet of the page as the browser leaves it. */
function stylesheet(name: string, sheet: object | null): HTMLLinkElement {
  const link = document.createElement('link')
  link.rel = 'stylesheet'
  link.href = `/assets/${name}.css`
  link.crossOrigin = ''
  Object.defineProperty(link, 'sheet', { value: sheet })
  document.head.append(link)
  return link
}
const links = () => [...document.head.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]')]
const names = () => links().map((link) => link.getAttribute('href'))
const at = (index: number): HTMLLinkElement => {
  const link = links()[index]
  if (link === undefined) throw new Error(`no stylesheet at ${index}`)
  return link
}

describe('stylesheetsAgain', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    document.head.replaceChildren()
  })
  afterEach(() => {
    vi.useRealTimers()
    document.head.replaceChildren()
  })

  it('has nothing to wait for when every stylesheet has arrived, or there is none', () => {
    expect(stylesheetsAgain()).toBeUndefined()
    const there = stylesheet('index', ARRIVED)
    expect(stylesheetsAgain()).toBeUndefined()
    expect(at(0)).toBe(there)
  })

  it('asks at once for the one that failed, in its place, and is done when it arrives', async () => {
    const first = stylesheet('first', ARRIVED)
    const failed = stylesheet('index', UNREADABLE)
    const last = stylesheet('last', ARRIVED)
    const done = vi.fn()
    void stylesheetsAgain()?.then(done)
    await vi.advanceTimersByTimeAsync(0)
    expect(names()).toEqual(['/assets/first.css', '/assets/index.css', '/assets/last.css'])
    expect(at(0)).toBe(first)
    expect(at(1)).not.toBe(failed)
    expect(at(1).getAttribute('crossorigin')).toBe('')
    expect(at(2)).toBe(last)
    expect(done).not.toHaveBeenCalled()

    const again = at(1)
    again.dispatchEvent(new Event('load'))
    await vi.advanceTimersByTimeAsync(5000)
    expect(done).toHaveBeenCalledOnce()
    expect(at(1)).toBe(again)
  })

  it('asks three times, each later than the last, and then lets the app be drawn', async () => {
    stylesheet('index', UNREADABLE)
    const done = vi.fn()
    void stylesheetsAgain()?.then(done)
    await vi.advanceTimersByTimeAsync(0)
    for (const milliseconds of [400, 1200]) {
      const asked = at(0)
      asked.dispatchEvent(new Event('error'))
      await vi.advanceTimersByTimeAsync(milliseconds - 1)
      expect(at(0)).toBe(asked)
      await vi.advanceTimersByTimeAsync(1)
      expect(at(0)).not.toBe(asked)
      expect(done).not.toHaveBeenCalled()
    }
    const third = at(0)
    third.dispatchEvent(new Event('error'))
    await vi.advanceTimersByTimeAsync(5000)
    expect(done).toHaveBeenCalledOnce()
    expect(links()).toEqual([third])
  })

  it.each([
    ['no sheet', null],
    ['a sheet that cannot be read', UNREADABLE],
    ['a sheet without a rule', { cssRules: [] }],
  ])('takes %s for one that failed', (_, sheet) => {
    stylesheet('index', sheet)
    expect(stylesheetsAgain()).toBeInstanceOf(Promise)
  })

  it('lets the app be drawn after three seconds when a request is never answered, and leaves it in the page', async () => {
    stylesheet('index', UNREADABLE)
    const done = vi.fn()
    void stylesheetsAgain()?.then(done)
    await vi.advanceTimersByTimeAsync(0)
    const asked = at(0)
    await vi.advanceTimersByTimeAsync(2999)
    expect(done).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(done).toHaveBeenCalledOnce()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(links()).toEqual([asked])
  })

  it('waits for all of those that failed', async () => {
    stylesheet('one', null)
    stylesheet('two', UNREADABLE)
    const done = vi.fn()
    void stylesheetsAgain()?.then(done)
    await vi.advanceTimersByTimeAsync(0)
    at(1).dispatchEvent(new Event('load'))
    await vi.advanceTimersByTimeAsync(0)
    expect(done).not.toHaveBeenCalled()
    at(0).dispatchEvent(new Event('load'))
    await vi.advanceTimersByTimeAsync(0)
    expect(done).toHaveBeenCalledOnce()
  })
})
