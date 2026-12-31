import { act, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useCallback, useRef, useState } from 'react'
import { useEscape } from '@/shared/whole'
import { Side } from './Side'
import { WithSide } from './WithSide'

const left = vi.fn()

/** A page whose button opens something beside it, in a screen that leaves something of its own at Escape. */
function Page() {
  const [isOpen, setOpen] = useState(false)
  const opener = useRef<HTMLElement>(null)
  const close = useCallback(() => setOpen(false), [])
  useEscape(true, left)
  return (
    <WithSide>
      <div data-testid="page">
        <button type="button" onClick={(event) => { opener.current = event.currentTarget; setOpen(true) }}>Open</button>
        <input aria-label="Search" />
        {isOpen ? <Side label="A task" opener={opener} onClose={close}><button type="button" onClick={close}>Close</button></Side> : null}
      </div>
    </WithSide>
  )
}
const open = async () => {
  const user = userEvent.setup()
  render(<Page />)
  await user.click(screen.getByRole('button', { name: 'Open' }))
  return user
}

beforeEach(() => left.mockClear())

describe('what is opened beside the page', () => {
  it('is drawn beside the page and not in it, named by its title', async () => {
    await open()
    const side = screen.getByRole('region', { name: 'A task' })
    expect(screen.getByTestId('page')).not.toContainElement(side)
    expect(side.parentElement).toHaveClass('units-side')
  })

  it('takes Escape before the screen it is in, which has the next one', async () => {
    const user = await open()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('region', { name: 'A task' })).toBeNull()
    expect(left).not.toHaveBeenCalled()
    await user.keyboard('{Escape}')
    expect(left).toHaveBeenCalledTimes(1)
  })

  it('leaves Escape to a field with something typed in it', async () => {
    const user = await open()
    await user.type(screen.getByRole('textbox', { name: 'Search' }), 'pass')
    await user.keyboard('{Escape}')
    expect(screen.getByRole('region', { name: 'A task' })).toBeInTheDocument()
  })

  it('gives the keyboard back to what it was opened from, and leaves it where it went on to by itself', async () => {
    const user = await open()
    await user.click(screen.getByRole('button', { name: 'Close' }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Open' })).toHaveFocus())
    await user.click(screen.getByRole('button', { name: 'Open' }))
    act(() => screen.getByRole('textbox', { name: 'Search' }).focus())
    await user.keyboard('{Escape}')
    await act(async () => undefined)
    expect(screen.queryByRole('region', { name: 'A task' })).toBeNull()
    expect(screen.getByRole('textbox', { name: 'Search' })).toHaveFocus()
  })
})
