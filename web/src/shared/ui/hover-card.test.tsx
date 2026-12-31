import { act, fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { playPopovers } from '@/test/popovers'
import { onDemand } from '../lib/loading'
import { HoverCard } from './hover-card'
import { cardPlaceOf, HoverCardContent } from './hover-card-content'

// How often files are asked for again by themselves is in askAgain.test.ts: here each load is one try.
vi.mock('../lib/loading/askAgain', () => ({ askAgain: (load: () => Promise<unknown>) => load() }))

/** The files of the card, here from the first test on. */
const here = onDemand(async () => HoverCardContent)
beforeAll(() => here.load())

beforeEach(() => playPopovers())
afterEach(() => vi.useRealTimers())

const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms))
const card = () => screen.queryByRole('dialog', { hidden: true })
const isOpen = () => card()?.dataset.open === 'open'
const mouse = { pointerType: 'mouse' }

describe('where the card stands', () => {
  const page = { width: 1000, height: 600 }
  const size = { width: 400, height: 200 }

  it('is beside the name on the right, and on its left where there is no room there', () => {
    expect(cardPlaceOf({ left: 100, top: 50, width: 200, height: 40 }, size, page, 'right')).toEqual({ left: 310, top: 50, most: 584 })
    expect(cardPlaceOf({ left: 600, top: 50, width: 200, height: 40 }, size, page, 'right')).toEqual({ left: 190, top: 50, most: 584 })
  })

  it('comes up where it would pass the lower edge, and never passes the upper one', () => {
    expect(cardPlaceOf({ left: 100, top: 560, width: 200, height: 40 }, size, page, 'right').top).toBe(392)
    expect(cardPlaceOf({ left: 100, top: 560, width: 200, height: 40 }, { width: 400, height: 900 }, page, 'right')).toEqual({ left: 310, top: 8, most: 584 })
  })

  it('is under the name where no side has room, and over it where there is more room there: never on the name', () => {
    const phone = { width: 390, height: 600 }
    const wide = { width: 374, height: 200 }
    expect(cardPlaceOf({ left: 20, top: 50, width: 200, height: 40 }, wide, phone, 'right')).toEqual({ left: 8, top: 100, most: 492 })
    expect(cardPlaceOf({ left: 20, top: 500, width: 200, height: 40 }, wide, phone, 'bottom')).toEqual({ left: 8, top: 290, most: 482 })
    // Higher than either side: it takes the larger one and scrolls in it.
    expect(cardPlaceOf({ left: 20, top: 400, width: 200, height: 40 }, { width: 374, height: 900 }, phone, 'bottom')).toEqual({ left: 8, top: 8, most: 382 })
  })
})

describe('a card on a name in a row', () => {
  const press = vi.fn()
  const show = () => {
    render(
      <button type="button" onClick={press}>
        <HoverCard
          card={here}
          failed="It did not come"
          content={(Content, stand) => (
            <Content label="Lead" stand={stand}>
              <button type="button" onClick={stand.onClose}>
                Go on
              </button>
            </Content>
          )}
        >
          <b>Lead</b>
        </HoverCard>
      </button>,
    )
    return screen.getByText('Lead')
  }
  beforeEach(() => press.mockReset())

  it('is made when the pointer has rested on the name, stays while the pointer is on the name or on the card, and is gone after that', () => {
    vi.useFakeTimers()
    const name = show()
    fireEvent.pointerEnter(name, mouse)
    wait(349)
    expect(card()).toBeNull()
    wait(1)
    expect(isOpen()).toBe(true)
    fireEvent.pointerLeave(name, mouse)
    wait(100)
    fireEvent.pointerEnter(card() as HTMLElement, mouse)
    wait(1000)
    expect(isOpen()).toBe(true)
    fireEvent.pointerLeave(card() as HTMLElement, mouse)
    wait(180)
    expect(isOpen()).toBe(false)
    wait(300)
    expect(card()).toBeNull()
  })

  it('does not open for a pointer that only passes, nor for a finger', () => {
    vi.useFakeTimers()
    const name = show()
    fireEvent.pointerEnter(name, mouse)
    wait(200)
    fireEvent.pointerLeave(name, mouse)
    wait(1000)
    fireEvent.pointerEnter(name, { pointerType: 'touch' })
    wait(1000)
    expect(card()).toBeNull()
  })

  it('goes at a press on the row and at Escape, and does not come back while the pointer stays', () => {
    vi.useFakeTimers()
    const name = show()
    fireEvent.pointerEnter(name, mouse)
    wait(350)
    fireEvent.pointerDown(name, mouse)
    wait(1000)
    expect(card()).toBeNull()
    fireEvent.pointerLeave(name, mouse)
    fireEvent.pointerEnter(name, mouse)
    wait(350)
    expect(isOpen()).toBe(true)
    fireEvent.keyDown(document.body, { key: 'a' })
    expect(isOpen()).toBe(true)
    fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(isOpen()).toBe(false)
  })

  it('goes at Escape also when something on it was pressed, and takes the key from what lies under it', () => {
    vi.useFakeTimers()
    fireEvent.pointerEnter(show(), mouse)
    wait(350)
    expect(fireEvent.keyDown(screen.getByRole('button', { name: 'Go on', hidden: true }), { key: 'Escape', isComposing: true })).toBe(true)
    expect(isOpen()).toBe(true)
    expect(fireEvent.keyDown(screen.getByRole('button', { name: 'Go on', hidden: true }), { key: 'Escape' })).toBe(false)
    expect(isOpen()).toBe(false)
    // A closed one leaves the key.
    expect(fireEvent.keyDown(document.body, { key: 'Escape' })).toBe(true)
  })

  it('comes back when the pointer does before the old one has gone', () => {
    vi.useFakeTimers()
    const name = show()
    fireEvent.pointerEnter(name, mouse)
    wait(350)
    fireEvent.pointerLeave(name, mouse)
    wait(180)
    fireEvent.pointerEnter(name, mouse)
    fireEvent.click(name)
    wait(350)
    expect(isOpen()).toBe(true)
    wait(1000)
    expect(isOpen()).toBe(true)
  })

  it('keeps what is pressed on it from the row, and closes when that says so', () => {
    vi.useFakeTimers()
    fireEvent.pointerEnter(show(), mouse)
    wait(350)
    fireEvent.click(screen.getByRole('button', { name: 'Go on', hidden: true }))
    expect(press).not.toHaveBeenCalled()
    expect(isOpen()).toBe(false)
    fireEvent.click(screen.getByText('Lead'))
    expect(press).toHaveBeenCalledTimes(1)
  })
})

describe('a card on a name that is a button', () => {
  const show = (card = here) => {
    render(
      <HoverCard
        isPressed
        card={card}
        failed="It did not come"
        content={(Content, stand) => (
          <Content label="Lead" stand={stand}>
            What it says
          </Content>
        )}
      >
        Lead
      </HoverCard>,
    )
    return screen.getByRole('button', { name: 'Lead' })
  }
  /** Files that come when the test says so. */
  const later = () => {
    let come = (): void => undefined
    const file = new Promise<typeof HoverCardContent>((resolve) => {
      come = () => resolve(HoverCardContent)
    })
    const fetchPart = vi.fn(() => file)
    return { come: () => come(), fetchPart, card: onDemand(fetchPart) }
  }

  it('opens at a press, says so, and closes at the next', async () => {
    const name = show()
    expect(name).toHaveAttribute('aria-expanded', 'false')
    await userEvent.click(name)
    expect(name).toHaveAttribute('aria-expanded', 'true')
    expect(card()).toHaveTextContent('What it says')
    await userEvent.click(name)
    expect(name).toHaveAttribute('aria-expanded', 'false')
  })

  it('closes at Escape alone, and leaves what lies under it open', async () => {
    const name = show()
    await userEvent.click(name)
    expect(fireEvent.keyDown(card() as HTMLElement, { key: 'Escape' })).toBe(false)
    expect(name).toHaveAttribute('aria-expanded', 'false')
  })

  it('stays when the pointer leaves, once it was pressed', () => {
    vi.useFakeTimers()
    const name = show()
    fireEvent.pointerEnter(name, mouse)
    wait(350)
    fireEvent.click(name, { detail: 1 })
    expect(isOpen()).toBe(true)
    fireEvent.pointerLeave(name, mouse)
    wait(1000)
    expect(isOpen()).toBe(true)
  })

  it('takes a keyboard to the card, and a pointer not', () => {
    const name = show()
    fireEvent.click(name, { detail: 1 })
    expect(card()).not.toHaveFocus()
    fireEvent.click(name, { detail: 1 })
    fireEvent.click(name, { detail: 0 })
    expect(card()).toHaveFocus()
  })

  it('takes a keyboard to a card that a resting pointer had opened', () => {
    vi.useFakeTimers()
    const name = show()
    fireEvent.pointerEnter(name, mouse)
    wait(350)
    expect(card()).not.toHaveFocus()
    fireEvent.click(name, { detail: 0 })
    expect(isOpen()).toBe(true)
    expect(card()).toHaveFocus()
  })

  it('leaves the keyboard where it is for a resting pointer, also after a keyboard had opened the card before', () => {
    vi.useFakeTimers()
    const name = show()
    fireEvent.click(name, { detail: 0 })
    expect(card()).toHaveFocus()
    fireEvent.keyDown(document.body, { key: 'Escape' })
    wait(300)
    expect(card()).toBeNull()
    fireEvent.pointerEnter(name, mouse)
    wait(350)
    expect(isOpen()).toBe(true)
    expect(card()).not.toHaveFocus()
  })

  it('does not take the keyboard back from a field it went on to while the files were on their way', async () => {
    const { card: source, come } = later()
    const name = show(source)
    render(<input aria-label="Elsewhere" />)
    act(() => name.focus())
    fireEvent.click(name, { detail: 0 })
    act(() => screen.getByRole('textbox').focus())
    await act(async () => come())
    expect(isOpen()).toBe(true)
    expect(screen.getByRole('textbox')).toHaveFocus()
  })

  it('leaves the keyboard where it is for a resting pointer after files that a keyboard asked for did not come', async () => {
    const fetchPart = vi.fn<() => Promise<typeof HoverCardContent>>().mockRejectedValueOnce(new Error('gone')).mockResolvedValue(HoverCardContent)
    const name = show(onDemand(fetchPart))
    await act(async () => fireEvent.click(name, { detail: 0 }))
    vi.useFakeTimers()
    fireEvent.pointerEnter(name, mouse)
    await act(() => vi.advanceTimersByTimeAsync(350))
    expect(isOpen()).toBe(true)
    expect(card()).not.toHaveFocus()
  })

  it('asks for the files when a pointer or a keyboard comes to the name, and not before', () => {
    const { card: source, fetchPart } = later()
    const name = show(source)
    expect(fetchPart).not.toHaveBeenCalled()
    act(() => name.focus())
    fireEvent.pointerEnter(name, mouse)
    expect(fetchPart).toHaveBeenCalledTimes(1)
  })

  it('waits for its files after a press and opens when they are here', async () => {
    const { card: source, come } = later()
    const name = show(source)
    fireEvent.click(name, { detail: 1 })
    expect(name).toHaveAttribute('aria-busy', 'true')
    expect(card()).toBeNull()
    await act(async () => come())
    expect(isOpen()).toBe(true)
    expect(name).toHaveAttribute('aria-busy', 'false')
  })

  it('does not open when its files come after a second press took the first back', async () => {
    const { card: source, come } = later()
    const name = show(source)
    fireEvent.click(name, { detail: 1 })
    fireEvent.click(name, { detail: 1 })
    await act(async () => come())
    expect(card()).toBeNull()
  })

  it('says that its files did not come after a press, and asks again at the next', async () => {
    const fetchPart = vi.fn<() => Promise<typeof HoverCardContent>>().mockRejectedValueOnce(new Error('gone')).mockResolvedValue(HoverCardContent)
    const name = show(onDemand(fetchPart))
    await act(async () => fireEvent.click(name, { detail: 1 }))
    expect(screen.getByText('It did not come')).toBeInTheDocument()
    await act(async () => fireEvent.click(name, { detail: 1 }))
    expect(isOpen()).toBe(true)
    expect(screen.queryByText('It did not come')).not.toBeInTheDocument()
  })

  it('says nothing of files that did not come when the pointer only rested on the name', async () => {
    vi.useFakeTimers()
    const name = show(onDemand(() => Promise.reject(new Error('gone'))))
    fireEvent.pointerEnter(name, mouse)
    wait(350)
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.queryByText('It did not come')).not.toBeInTheDocument()
    expect(name).toHaveAttribute('aria-busy', 'false')
  })
})
