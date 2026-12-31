import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { useEffect, useRef, useState } from 'react'
import { playPopovers } from './popovers'

beforeEach(playPopovers)

/** Opens its popover from an effect some time after the press, as a part does whose file comes later: React then draws by itself, and not inside a call of the test's. */
function OpensLate() {
  const [isHere, setHere] = useState(false)
  const [isOpen, setOpen] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (isHere) box.current?.showPopover()
  }, [isHere])
  return (
    <>
      <button type="button" aria-expanded={isOpen} onClick={() => setTimeout(() => setHere(true))}>Open</button>
      <div ref={box} popover="auto" onToggle={(event) => setOpen(event.newState === 'open')}>Words</div>
    </>
  )
}

it('tells a part that its popover is open, also when the part opened it from an effect', async () => {
  render(<OpensLate />)
  fireEvent.click(screen.getByRole('button'))
  await waitFor(() => expect(screen.getByRole('button')).toHaveAttribute('aria-expanded', 'true'))
  expect(screen.getByText('Words')).toBeVisible()
})
