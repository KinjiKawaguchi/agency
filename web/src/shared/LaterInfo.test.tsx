import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '../i18n'
import { LaterInfo } from './LaterInfo'
import { ToastProvider } from './Toasts'

const file = vi.hoisted(() => ({ isHere: false, let: (): void => undefined }))
vi.mock('./partInfo', async () => {
  const info = await vi.importActual<typeof import('./ui/info')>('./ui/info')
  const load = () => new Promise<void>((resolve) => {
    file.let = () => {
      file.isHere = true
      resolve()
    }
  })
  return { partInfo: { now: () => (file.isHere ? info : undefined), load } }
})

// The tests' page has no popover: this says what the browser would, and when it would, in a task of its own.
beforeEach(() => {
  file.isHere = false
  file.let = () => undefined
  HTMLElement.prototype.showPopover = function (this: HTMLElement) {
    setTimeout(() => fireEvent(this, Object.assign(new Event('toggle'), { newState: 'open' })))
  }
})

const line = () => render(
  <I18nProvider initial="en">
    <ToastProvider>
      <p role="alert">
        <LaterInfo said="Not delivered." label="Not delivered. Details" isTrouble>The agent left.</LaterInfo>
      </p>
    </ToastProvider>
  </I18nProvider>,
)
const mark = () => screen.getByRole('button', { name: /^Not delivered\./ })
const behind = () => document.getElementById(mark().getAttribute('aria-controls') ?? '')

it('leaves the line as it is when the file comes, so that it is not read out again, and opens at the first press', async () => {
  line()
  const first = mark()
  await act(async () => new Promise((done) => setTimeout(done, 300)))
  await act(async () => file.let())
  expect(file.isHere).toBe(true)
  expect(mark()).toBe(first)
  expect(mark()).toHaveAttribute('aria-expanded', 'false')

  await userEvent.tab()
  expect(first).toHaveFocus()
  await userEvent.keyboard('{Enter}')
  await waitFor(() => expect(mark()).toHaveAttribute('aria-expanded', 'true'))
  expect(mark()).toHaveFocus()
  expect(behind()).toHaveTextContent('The agent left.')
})

it('opens once the file is here when it is pressed before', async () => {
  line()
  await userEvent.click(mark())
  expect(mark()).toHaveAttribute('aria-expanded', 'false')
  await act(async () => file.let())
  await waitFor(() => expect(mark()).toHaveAttribute('aria-expanded', 'true'))
  expect(behind()).toHaveTextContent('The agent left.')
})

it('takes no focus back from where the reader went while the file was on its way', async () => {
  render(<input aria-label="Message" />)
  line()
  await userEvent.click(mark())
  await userEvent.click(screen.getByLabelText('Message'))
  await act(async () => file.let())
  expect(behind()).toHaveTextContent('The agent left.')
  expect(screen.getByLabelText('Message')).toHaveFocus()
  expect(mark()).toHaveAttribute('aria-expanded', 'false')
})

it('is the real one as soon as the mouse is over it, with the focus it had, and not for a finger that passes', async () => {
  line()
  await act(async () => new Promise((done) => setTimeout(done, 300)))
  await act(async () => file.let())
  await userEvent.tab()
  const first = mark()
  fireEvent.pointerEnter(first, { pointerType: 'touch' })
  expect(mark()).toBe(first)
  fireEvent.pointerEnter(first, { pointerType: 'mouse' })
  expect(behind()).toHaveTextContent('The agent left.')
  expect(mark()).toHaveFocus()
})

it('stays as it is when the mouse has left before the file came', async () => {
  line()
  const first = mark()
  fireEvent.pointerEnter(first, { pointerType: 'mouse' })
  fireEvent.pointerLeave(first, { pointerType: 'mouse' })
  await act(async () => new Promise((done) => setTimeout(done, 300)))
  await act(async () => file.let())
  expect(mark()).toBe(first)
})

it('is the real one from the first draw where the file is here', () => {
  file.isHere = true
  line()
  expect(behind()).toHaveTextContent('The agent left.')
})
