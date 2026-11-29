import { act, fireEvent, render, screen } from '@testing-library/react'
import { StrictMode } from 'react'
import { ToastProvider, useToast } from './Toasts'

function Say({ tone }: { tone?: 'info' | 'error' }) {
  const toast = useToast()
  return <button onClick={() => toast('Saved', tone)}>say</button>
}

const say = () => fireEvent.click(screen.getByRole('button', { name: 'say' }))

describe('the notices a page shows', () => {
  beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: false }))
  afterEach(() => vi.useRealTimers())

  it('shows a notice and takes it away after its time: an error stays longer than an information', () => {
    render(
      <ToastProvider>
        <Say tone="error" />
      </ToastProvider>,
    )
    say()
    expect(screen.getByText('Saved')).toBeInTheDocument()
    act(() => void vi.advanceTimersByTime(7_999))
    expect(screen.getByText('Saved')).toBeInTheDocument()
    act(() => void vi.advanceTimersByTime(1))
    expect(screen.queryByText('Saved')).not.toBeInTheDocument()
    expect(vi.getTimerCount()).toBe(0)
  })

  it('leaves no timer behind when the page goes while a notice is up', () => {
    const { unmount } = render(
      <ToastProvider>
        <Say />
      </ToastProvider>,
    )
    say()
    say()
    expect(vi.getTimerCount()).toBe(2)
    unmount()
    expect(vi.getTimerCount()).toBe(0)
  })

  it('still takes a notice away under StrictMode, which runs the page’s effects twice', () => {
    render(
      <StrictMode>
        <ToastProvider>
          <Say />
        </ToastProvider>
      </StrictMode>,
    )
    say()
    act(() => void vi.advanceTimersByTime(4_500))
    expect(screen.queryByText('Saved')).not.toBeInTheDocument()
  })
})
