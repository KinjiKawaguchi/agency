import { act, fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { Info, placeOf } from './info'

// The tests' page has no popover: these say what the browser would, and tell the part of it as the browser does.
const toggle = (box: HTMLElement, newState: 'open' | 'closed') => {
  if ((box.dataset.open === 'open') === (newState === 'open')) return
  box.dataset.open = newState
  fireEvent(box, Object.assign(new Event('toggle'), { newState }))
}
beforeEach(() => {
  HTMLElement.prototype.showPopover = function (this: HTMLElement) {
    toggle(this, 'open')
  }
  HTMLElement.prototype.hidePopover = function (this: HTMLElement) {
    toggle(this, 'closed')
  }
})
afterEach(() => vi.useRealTimers())

const show = () => {
  render(<Info label="About it">What it is.</Info>)
  return { mark: screen.getByRole('button', { name: 'About it' }), box: screen.getByText('What it is.') }
}
const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms))

describe('Info', () => {
  it('opens at a press, says so, and closes at the next', async () => {
    const { mark } = show()
    expect(mark).toHaveAttribute('aria-expanded', 'false')
    await userEvent.click(mark)
    expect(mark).toHaveAttribute('aria-expanded', 'true')
    await userEvent.click(mark)
    expect(mark).toHaveAttribute('aria-expanded', 'false')
  })

  it('opens when the pointer rests on it, and closes when the pointer is away from both', () => {
    vi.useFakeTimers()
    const { mark, box } = show()
    fireEvent.pointerEnter(mark, { pointerType: 'mouse' })
    wait(199)
    expect(mark).toHaveAttribute('aria-expanded', 'false')
    wait(1)
    expect(mark).toHaveAttribute('aria-expanded', 'true')
    fireEvent.pointerLeave(mark, { pointerType: 'mouse' })
    wait(100)
    fireEvent.pointerEnter(box, { pointerType: 'mouse' })
    wait(1000)
    expect(mark).toHaveAttribute('aria-expanded', 'true')
    fireEvent.pointerLeave(box, { pointerType: 'mouse' })
    wait(150)
    expect(mark).toHaveAttribute('aria-expanded', 'false')
  })

  it('stays when the pointer leaves, once it was pressed', () => {
    vi.useFakeTimers()
    const { mark } = show()
    fireEvent.pointerEnter(mark, { pointerType: 'mouse' })
    wait(200)
    fireEvent.click(mark)
    fireEvent.pointerLeave(mark, { pointerType: 'mouse' })
    wait(1000)
    expect(mark).toHaveAttribute('aria-expanded', 'true')
  })

  it('leaves a finger to its press: a touch does not open it by resting', () => {
    vi.useFakeTimers()
    const { mark } = show()
    fireEvent.pointerEnter(mark, { pointerType: 'touch' })
    wait(1000)
    expect(mark).toHaveAttribute('aria-expanded', 'false')
  })
})

describe('where it stands', () => {
  const page = { width: 400, height: 600 }
  const mark = (left: number, top: number) => new DOMRect(left, top, 24, 24)

  it('is under the mark', () => expect(placeOf(mark(20, 100), 200, 80, page)).toEqual({ left: 20, top: 130 }))
  it('prefers the space above when asked to keep the content below clear', () => {
    expect(placeOf(mark(20, 100), 200, 80, page, true)).toEqual({ left: 20, top: 14 })
  })
  it('keeps off the right and the left edge', () => {
    expect(placeOf(mark(350, 100), 200, 80, page).left).toBe(192)
    expect(placeOf(mark(2, 100), 200, 80, page).left).toBe(8)
  })
  it('is over the mark where there is no room below, and below where there is none above either', () => {
    expect(placeOf(mark(20, 500), 200, 80, page).top).toBe(414)
    expect(placeOf(mark(20, 40), 200, 580, page).top).toBe(70)
  })
})
