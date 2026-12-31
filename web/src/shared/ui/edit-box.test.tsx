import { fireEvent, render, screen } from '@testing-library/react'
import { useRef } from 'react'
import { EditBox, placeOfBox } from './edit-box'

const pressOn = (target: HTMLElement): void => {
  fireEvent.pointerDown(target)
  fireEvent.pointerUp(target)
}

const BOX = { width: 324, height: 300 }
const PAGE = { width: 1000, height: 800 }

describe('where a small form stands', () => {
  it('is under its button, with the right edges in one line', () => {
    expect(placeOfBox({ right: 900, top: 100, bottom: 136 }, BOX, PAGE)).toEqual({ left: 576, top: 142 })
  })

  it('is over the button where there is no room below, and in the window where there is none above either', () => {
    expect(placeOfBox({ right: 900, top: 700, bottom: 736 }, BOX, PAGE)).toEqual({ left: 576, top: 394 })
    expect(placeOfBox({ right: 900, top: 200, bottom: 236 }, BOX, { width: 1000, height: 400 })).toEqual({ left: 576, top: 92 })
  })

  it('stays in the window when its button was scrolled out of it', () => {
    expect(placeOfBox({ right: 900, top: -200, bottom: -164 }, BOX, PAGE).top).toBe(8)
    expect(placeOfBox({ right: 900, top: 1300, bottom: 1336 }, BOX, PAGE).top).toBe(492)
    expect(placeOfBox({ right: 900, top: 10, bottom: 46 }, { width: 324, height: 900 }, PAGE).top).toBe(8)
  })

  it('never passes an edge: on a phone it keeps 8 px at both sides', () => {
    expect(placeOfBox({ right: 100, top: 100, bottom: 136 }, BOX, { width: 390, height: 800 }).left).toBe(8)
    expect(placeOfBox({ right: 389, top: 100, bottom: 136 }, BOX, { width: 390, height: 800 }).left).toBe(58)
  })
})

describe('a small form beside its button', () => {
  function Shown({ isBusy = false, onClose }: { isBusy?: boolean; onClose: () => void }) {
    const button = useRef<HTMLButtonElement>(null)
    return (
      <>
        <button ref={button} type="button">Settings</button>
        <p>The page</p>
        <EditBox button={button} label="Settings of it" isBusy={isBusy} onClose={onClose}>
          <input aria-label="How much" />
        </EditBox>
      </>
    )
  }

  it('opens as it is drawn, and takes the focus', () => {
    render(<Shown onClose={vi.fn()} />)
    expect(screen.getByRole('dialog', { name: 'Settings of it' })).toHaveFocus()
  })

  it('is closed by Escape, which nothing under it hears, and by a press outside, but not by one in it or on its button', () => {
    const close = vi.fn()
    const under = vi.fn()
    document.body.addEventListener('keydown', under)
    render(<Shown onClose={close} />)
    pressOn(screen.getByLabelText('How much'))
    pressOn(screen.getByRole('button', { name: 'Settings' }))
    expect(close).not.toHaveBeenCalled()
    pressOn(screen.getByText('The page'))
    expect(close).toHaveBeenCalledTimes(1)
    fireEvent.keyDown(screen.getByLabelText('How much'), { key: 'Escape' })
    expect(close).toHaveBeenCalledTimes(2)
    expect(under).not.toHaveBeenCalled()
    document.body.removeEventListener('keydown', under)
  })

  it('stays when a finger scrolls the page behind it, and when a press began in the box', () => {
    const close = vi.fn()
    render(<Shown onClose={close} />)
    const page = screen.getByText('The page')
    fireEvent.pointerDown(page)
    fireEvent.pointerCancel(page)
    fireEvent.pointerUp(page)
    fireEvent.pointerDown(screen.getByLabelText('How much'))
    fireEvent.pointerUp(page)
    expect(close).not.toHaveBeenCalled()
  })

  it('stays while what was filled in is sent, with nothing under it hearing Escape, and leaves the Escape of a word that is being composed alone', () => {
    const close = vi.fn()
    const under = vi.fn()
    document.body.addEventListener('keydown', under)
    const { rerender } = render(<Shown isBusy onClose={close} />)
    pressOn(screen.getByText('The page'))
    fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(under).not.toHaveBeenCalled()
    document.body.removeEventListener('keydown', under)
    rerender(<Shown onClose={close} />)
    fireEvent.keyDown(document.body, { key: 'Escape', isComposing: true })
    expect(close).not.toHaveBeenCalled()
  })

  it('gives the focus back to its button when it goes with the focus in it, and takes it from nowhere else', () => {
    const { rerender } = render(<Gone isOpen />)
    screen.getByLabelText('How much').focus()
    rerender(<Gone isOpen={false} />)
    expect(screen.getByRole('button', { name: 'Settings' })).toHaveFocus()
    rerender(<Gone isOpen />)
    screen.getByRole('button', { name: 'Another' }).focus()
    rerender(<Gone isOpen={false} />)
    expect(screen.getByRole('button', { name: 'Another' })).toHaveFocus()
  })
})

function Gone({ isOpen }: { isOpen: boolean }) {
  const button = useRef<HTMLButtonElement>(null)
  return (
    <>
      <button ref={button} type="button">Settings</button>
      <button type="button">Another</button>
      {isOpen ? (
        <EditBox button={button} label="Settings of it" isBusy={false} onClose={() => undefined}>
          <input aria-label="How much" />
        </EditBox>
      ) : null}
    </>
  )
}
