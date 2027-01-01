import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '../i18n'
import { PartAbout } from './PartAbout'
import { ToastProvider } from './Toasts'

const file = vi.hoisted(() => ({ asked: 0, comes: false, isHere: false }))
vi.mock('./partInfo', async () => {
  const info = await vi.importActual<typeof import('./ui/info')>('./ui/info')
  const load = async () => {
    file.asked += 1
    if (!file.comes) throw new Error('no connection')
    file.isHere = true
  }
  return { partInfo: { now: () => (file.isHere ? info : undefined), load } }
})

// The tests' page has no popover: this says what the browser would, and when it would, in a task of its own.
beforeEach(() => {
  HTMLElement.prototype.showPopover = function (this: HTMLElement) {
    setTimeout(() => fireEvent(this, Object.assign(new Event('toggle'), { newState: 'open' })))
  }
})

const FAILED = 'This part could not be loaded.'
const mark = () => screen.getByRole('button', { name: 'About “Targets”' })

it('stands beside the title while its file does not come, only a press says so and asks again, and opens once the file is here', async () => {
  const user = userEvent.setup()
  render(
    <I18nProvider initial="en">
      <ToastProvider>
        <PartAbout title="Targets">A value to reach by a date.</PartAbout>
      </ToastProvider>
    </I18nProvider>,
  )
  expect(mark()).toBeInTheDocument()
  await waitFor(() => expect(file.asked).toBe(1))
  await act(async () => undefined)
  expect(screen.queryByText(FAILED)).not.toBeInTheDocument()
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()

  await user.click(mark())
  expect(await screen.findByText(FAILED)).toBeInTheDocument()
  await user.click(mark())
  // Each press that failed says so.
  await waitFor(() => expect(screen.getAllByText(FAILED)).toHaveLength(2))

  file.comes = true
  await user.click(mark())
  await waitFor(() => expect(mark()).toHaveAttribute('aria-expanded', 'true'))
  expect(mark()).toHaveFocus()
  expect(document.getElementById(mark().getAttribute('aria-controls') ?? '')).toHaveTextContent('A value to reach by a date.')
  expect(file.asked).toBe(4)
})
