import { act, fireEvent, render, screen } from '@testing-library/react'
import { Command } from './command'
import { I18nProvider } from '@/i18n'

const COMMAND = 'agency root-recovery --org acme'
const show = () => render(<I18nProvider initial="en"><Command>{COMMAND}</Command></I18nProvider>)
const withClipboard = (writeText: (text: string) => Promise<void>) => Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })

beforeEach(() => vi.useFakeTimers())
afterEach(() => {
  vi.useRealTimers()
  Reflect.deleteProperty(navigator, 'clipboard')
})

describe('a command to copy', () => {
  it('copies the command as it is written, says so, and offers it again after a moment', async () => {
    const written: string[] = []
    withClipboard(async (text) => void written.push(text))
    show()
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
    await act(async () => void fireEvent.click(screen.getByRole('button', { name: 'Copy the command' })))
    expect(written).toEqual([COMMAND])
    expect(screen.getByRole('button', { name: 'Copied' })).toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent('Copied')
    act(() => void vi.advanceTimersByTime(1599))
    expect(screen.getByRole('button', { name: 'Copied' })).toBeInTheDocument()
    act(() => void vi.advanceTimersByTime(1))
    expect(screen.getByRole('button', { name: 'Copy the command' })).toBeInTheDocument()
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
  })

  it('says what its button copies where that is no command, and takes the keyboard where it is asked to', () => {
    render(<I18nProvider initial="en"><Command copy="Copy the link" autoFocus>{COMMAND}</Command></I18nProvider>)
    expect(screen.getByRole('button', { name: 'Copy the link' })).toHaveFocus()
  })

  it.each([
    ['refuses it', () => withClipboard(() => Promise.reject(new Error('no')))],
    ['has none', () => undefined],
  ])('does not say that it was copied where the browser %s', async (_why, prepare) => {
    prepare()
    show()
    await act(async () => void fireEvent.click(screen.getByRole('button', { name: 'Copy the command' })))
    expect(screen.queryByRole('button', { name: 'Copied' })).toBeNull()
    expect(screen.getByText(COMMAND)).toBeInTheDocument()
  })
})
