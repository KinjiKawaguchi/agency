import { fireEvent, render, screen } from '@testing-library/react'
import { useRef } from 'react'
import { useCloseOnEscape } from './windowKeys'

function Window({ isExplained, close }: { isExplained: boolean; close: () => void }) {
  const inside = useRef<HTMLElement>(null)
  useCloseOnEscape(inside, close, true)
  return (
    <aside ref={inside}>
      <button type="button" data-slot="info" aria-expanded={isExplained}>
        About it
      </button>
    </aside>
  )
}

describe('Escape in the open window', () => {
  it('closes an explanation that is open in it and leaves the window, and closes the window at the next press', () => {
    const close = vi.fn()
    const { rerender } = render(<Window isExplained close={close} />)
    fireEvent.keyDown(screen.getByRole('button'), { key: 'Escape' })
    fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(close).not.toHaveBeenCalled()
    rerender(<Window isExplained={false} close={close} />)
    fireEvent.keyDown(screen.getByRole('button'), { key: 'Escape' })
    expect(close).toHaveBeenCalledTimes(1)
  })
})
