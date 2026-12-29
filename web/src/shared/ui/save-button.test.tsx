import { act, fireEvent, render, screen } from '@testing-library/react'
import { SaveButton } from './save-button'

const words = { idle: 'Save', pending: 'Saving', success: 'Saved', error: 'Try again' }
const show = (status: 'idle' | 'pending' | 'success' | 'error', onClick = vi.fn()) => <SaveButton status={status} words={words} onClick={onClick} />
const pass = (ms: number) => act(() => vi.advanceTimersByTime(ms))

describe('SaveButton', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('says that it is saving only when the save takes a while', () => {
    const { rerender } = render(show('idle'))
    rerender(show('pending'))
    pass(299)
    expect(screen.getByRole('button', { name: 'Save' })).toBeInTheDocument()
    pass(1)
    expect(screen.getByRole('button', { name: 'Saving' })).toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent('Saving')
  })

  it('says that it is saved, and is a save button again after two seconds', () => {
    const { rerender } = render(show('pending'))
    pass(300)
    rerender(show('success'))
    expect(screen.getByRole('button', { name: 'Saved' })).toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent('Saved')
    pass(2000)
    expect(screen.getByRole('button', { name: 'Save' })).toBeInTheDocument()
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
  })

  it('cannot be pressed a second time while it is sent, from the first moment, and keeps the focus', () => {
    const onClick = vi.fn()
    const { rerender } = render(show('idle', onClick))
    const button = screen.getByRole('button')
    button.focus()
    fireEvent.click(button)
    rerender(show('pending', onClick))
    fireEvent.click(button)
    expect(onClick).toHaveBeenCalledTimes(1)
    expect(button).toHaveFocus()
  })

  it('offers to try again after a failure, for as long as it is not pressed', () => {
    const onClick = vi.fn()
    const { rerender } = render(show('pending', onClick))
    pass(300)
    rerender(show('error', onClick))
    pass(60_000)
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(onClick).toHaveBeenCalledTimes(1)
  })

  it('keeps the classes it is given when it failed', () => {
    const button = (status: 'idle' | 'error') => <SaveButton status={status} words={words} className="w-full" />
    const { rerender } = render(button('idle'))
    expect(screen.getByRole('button')).toHaveClass('w-full')
    rerender(button('error'))
    expect(screen.getByRole('button')).toHaveClass('w-full', 'text-destructive-text')
  })

  it('goes from a failure to a quick success without saying anything between', () => {
    const { rerender } = render(show('error'))
    rerender(show('pending'))
    pass(299)
    expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument()
    rerender(show('success'))
    expect(screen.getByRole('button', { name: 'Saved' })).toBeInTheDocument()
  })
})
