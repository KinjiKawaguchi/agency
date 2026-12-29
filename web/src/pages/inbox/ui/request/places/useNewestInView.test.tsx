import { fireEvent, render } from '@testing-library/react'
import { useNewestInView } from './useNewestInView'

/** The height of each comment, and of the list they scroll in. */
const EACH = 100
const ROOM = 200

function List({ count, isNewestMine = false, hasMarked = false }: { count: number; isNewestMine?: boolean; hasMarked?: boolean }) {
  const { list, onScroll } = useNewestInView(count, isNewestMine, hasMarked)
  return <div data-testid="list" ref={list} onScroll={onScroll} />
}

/** The list with that many comments; `at` is how far down it is scrolled, and jsdom's list is given the heights it would have. */
function drawn(first: number, props: { hasMarked?: boolean } = {}) {
  let count = first
  let at = 0
  const heights = { scrollHeight: () => count * EACH, clientHeight: () => ROOM }
  for (const [name, get] of Object.entries(heights)) vi.spyOn(HTMLElement.prototype, name as 'scrollHeight', 'get').mockImplementation(get)
  vi.spyOn(HTMLElement.prototype, 'scrollTop', 'get').mockImplementation(() => at)
  vi.spyOn(HTMLElement.prototype, 'scrollTop', 'set').mockImplementation((to) => {
    at = Math.min(to, count * EACH - ROOM)
  })
  const { getByTestId, rerender } = render(<List count={count} {...props} />)
  return {
    at: () => at,
    scrollTo: (to: number) => {
      at = to
      fireEvent.scroll(getByTestId('list'))
    },
    comes: (isNewestMine = false) => {
      count += 1
      rerender(<List count={count} isNewestMine={isNewestMine} {...props} />)
    },
  }
}

afterEach(() => vi.restoreAllMocks())

describe('the newest comment', () => {
  it('is in view as the list opens, and as one comes while the list stands at its end', () => {
    const list = drawn(6)
    expect(list.at()).toBe(400)
    list.comes()
    expect(list.at()).toBe(500)
  })

  it('leaves whoever reads an older one where they are, and is followed again once they are back at the end', () => {
    const list = drawn(6)
    list.scrollTo(100)
    list.comes()
    expect(list.at()).toBe(100)
    list.scrollTo(490)
    list.comes()
    expect(list.at()).toBe(600)
  })

  it('is gone to from anywhere when it is one’s own', () => {
    const list = drawn(6)
    list.scrollTo(0)
    list.comes(true)
    expect(list.at()).toBe(500)
  })

  it('is not gone to where another comment was asked for', () => {
    const list = drawn(6, { hasMarked: true })
    expect(list.at()).toBe(0)
    list.comes()
    expect(list.at()).toBe(0)
  })
})
