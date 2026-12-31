import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { askAgain } from './askAgain'
import { onDemand, useOnDemand, type OnDemand } from './onDemand'

// How often and when files are asked for again by themselves is in askAgain.test.ts: here each load is one try.
vi.mock('./askAgain', () => ({ askAgain: vi.fn((load: () => Promise<unknown>) => load()) }))

function Harness({ source }: { source: OnDemand<string> }) {
  const { part, failures, ask, warm } = useOnDemand(source)
  return (
    <button type="button" onPointerEnter={warm} onClick={ask}>
      {part ?? (failures > 0 ? `failed ${failures}` : 'not here')}
    </button>
  )
}

describe('a part whose files come when they are asked for', () => {
  it('is asked for once, and there from the first draw of whoever comes later', async () => {
    const load = vi.fn(() => Promise.resolve('the part'))
    const source = onDemand(load)
    const user = userEvent.setup()
    const { unmount } = render(<Harness source={source} />)
    expect(screen.getByRole('button')).toHaveTextContent('not here')
    expect(load).not.toHaveBeenCalled()
    await user.click(screen.getByRole('button'))
    expect(await screen.findByText('the part')).toBeInTheDocument()
    unmount()
    render(<Harness source={source} />)
    expect(screen.getByRole('button')).toHaveTextContent('the part')
    expect(load).toHaveBeenCalledOnce()
    expect(askAgain).toHaveBeenCalledExactlyOnceWith(load)
  })

  it('says how many loads in a row failed, and asks again at the next press', async () => {
    const load = vi.fn<() => Promise<string>>().mockRejectedValueOnce(new Error('gone')).mockRejectedValueOnce(new Error('gone')).mockRejectedValueOnce(new Error('gone')).mockResolvedValue('the part')
    const user = userEvent.setup()
    render(<Harness source={onDemand(load)} />)
    // The pointer reaches the button before the press: that load fails too, and is not told.
    await user.hover(screen.getByRole('button'))
    await act(() => Promise.resolve())
    expect(screen.getByRole('button')).toHaveTextContent('not here')
    await user.click(screen.getByRole('button'))
    expect(await screen.findByText('failed 1')).toBeInTheDocument()
    await user.click(screen.getByRole('button'))
    expect(await screen.findByText('failed 2')).toBeInTheDocument()
    await user.click(screen.getByRole('button'))
    expect(await screen.findByText('the part')).toBeInTheDocument()
  })
})
