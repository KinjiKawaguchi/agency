import { fireEvent, render, screen } from '@testing-library/react'
import { useState } from 'react'
import { PlainDialog } from './plain-dialog'

// The tests' page cannot show a dialog over the others: these open and close one, as far as the part sees it.
beforeAll(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterAll(() => {
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal')
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})

function Opened({ onLeave }: { onLeave?: () => void }) {
  const [isOpen, setOpen] = useState(false)
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>Open</button>
      {isOpen ? (
        <PlainDialog title="Add a goal" end={<button type="button" onClick={() => setOpen(false)}>Close</button>} onLeave={onLeave ?? (() => setOpen(false))}>
          <input aria-label="Value" />
        </PlainDialog>
      ) : null}
    </>
  )
}

const open = () => {
  const opener = screen.getByRole('button', { name: 'Open' })
  opener.focus()
  fireEvent.click(opener)
  return screen.getByRole('dialog', { name: 'Add a goal' })
}
const escape = (dialog: HTMLElement) => fireEvent(dialog, new Event('cancel', { cancelable: true }))

it('is named by its heading and shown over the page', () => {
  render(<Opened />)
  const dialog = open()
  expect(dialog).toHaveAttribute('open')
  expect(screen.getByRole('heading', { level: 2, name: 'Add a goal' })).toBeInTheDocument()
})

it('goes on Escape, and the focus is back on what opened it', () => {
  render(<Opened />)
  const dialog = open()
  screen.getByRole('textbox').focus()
  escape(dialog)
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(screen.getByRole('button', { name: 'Open' })).toHaveFocus()
})

it('gives the focus back also when a button in it closes it', () => {
  render(<Opened />)
  open()
  const close = screen.getByRole('button', { name: 'Close' })
  close.focus()
  fireEvent.click(close)
  expect(screen.getByRole('button', { name: 'Open' })).toHaveFocus()
})

it('stays with what was typed while its owner keeps it, also when the browser closes it by itself', () => {
  const onLeave = vi.fn()
  render(<Opened onLeave={onLeave} />)
  const dialog = open()
  fireEvent.change(screen.getByRole('textbox'), { target: { value: '60' } })
  // Not prevented, a browser would close it at once.
  expect(escape(dialog)).toBe(false)
  expect(onLeave).toHaveBeenCalledTimes(1)
  dialog.removeAttribute('open')
  fireEvent(dialog, new Event('close'))
  expect(dialog).toHaveAttribute('open')
  expect(screen.getByRole('textbox')).toHaveValue('60')
})

it('is not shown a second time while it is open', () => {
  render(<Opened />)
  const dialog = open()
  const shown = vi.spyOn(HTMLDialogElement.prototype, 'showModal')
  fireEvent(dialog, new Event('close'))
  expect(shown).not.toHaveBeenCalled()
})
