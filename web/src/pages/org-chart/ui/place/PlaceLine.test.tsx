import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '@/i18n'
import { PlaceLine } from './PlaceLine'

// The tests' page has no popover: these say what the browser would, and tell the part of it as the browser does.
const toggle = (box: HTMLElement, newState: 'open' | 'closed') => fireEvent(box, Object.assign(new Event('toggle'), { newState }))
beforeEach(() => {
  HTMLElement.prototype.showPopover = function (this: HTMLElement) {
    toggle(this, 'open')
  }
  HTMLElement.prototype.hidePopover = function (this: HTMLElement) {
    toggle(this, 'closed')
  }
})
afterEach(() => vi.useRealTimers())

const show = (way: readonly string[]) =>
  render(
    <I18nProvider initial="en">
      <PlaceLine org="Acme" way={way} name="App" />
    </I18nProvider>,
  )
const line = () => screen.getByRole('button', { name: 'Product › Development. Show the place in the org' })
const levels = () => [...document.querySelectorAll('.place li')].map((one) => one.textContent)
const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms))

describe('the line that names a place', () => {
  it('shows the way from the org down at a press, with the last level marked, and closes at the next', async () => {
    const user = userEvent.setup()
    show(['Product', 'Development'])
    expect(levels()).toEqual([])
    await user.click(line())
    expect(line()).toHaveAttribute('aria-expanded', 'true')
    await waitFor(() => expect(levels()).toEqual(['Acme', 'Product', 'Development', 'App']))
    expect(document.querySelector('.place [aria-current]')).toHaveTextContent('App')
    await user.click(line())
    expect(line()).toHaveAttribute('aria-expanded', 'false')
  })

  it('opens when the pointer rests on it, and closes when the pointer goes away', () => {
    vi.useFakeTimers()
    show(['Product', 'Development'])
    fireEvent.pointerEnter(line(), { pointerType: 'mouse' })
    wait(199)
    expect(line()).toHaveAttribute('aria-expanded', 'false')
    wait(1)
    expect(line()).toHaveAttribute('aria-expanded', 'true')
    fireEvent.pointerLeave(line(), { pointerType: 'mouse' })
    wait(180)
    expect(line()).toHaveAttribute('aria-expanded', 'false')
  })

  it('is not there for what stands at the top', () => {
    show([])
    expect(screen.queryByRole('button')).toBeNull()
  })
})
