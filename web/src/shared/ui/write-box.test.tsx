import { createRef } from 'react'
import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '@/i18n'
import { WriteBox, WriteField, WriteSend } from './write-box'

const field = () => screen.getByRole('textbox', { name: 'Message' })
const send = () => screen.getByRole('button', { name: 'Send' })
const shown = (ui: React.ReactNode) => render(<I18nProvider initial="en">{ui}</I18nProvider>)

describe('the box to write in', () => {
  it('has the field, the microphone and the button that sends, in that order of the Tab key', async () => {
    const user = userEvent.setup()
    shown(<WriteBox voice={<button type="button">Voice</button>} send={<WriteSend label="Send" />}><WriteField aria-label="Message" /></WriteBox>)
    const order = [field(), screen.getByRole('button', { name: 'Voice' }), send()]
    for (const one of order) {
      await user.tab()
      expect(one).toHaveFocus()
      expect(one.closest('[data-slot="write-box"]')).not.toBeNull()
    }
  })

  it('starts as one line, and gives its field to whoever draws it', () => {
    const ref = createRef<HTMLTextAreaElement>()
    shown(<WriteBox voice={null} send={null}><WriteField ref={ref} aria-label="Message" aria-invalid /></WriteBox>)
    expect(ref.current).toBe(field())
    expect(field()).toHaveAttribute('rows', '1')
    expect(field()).toHaveAttribute('aria-invalid', 'true')
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('sends nothing by itself: a press is handed on, and a key is left to the page', () => {
    const onClick = vi.fn()
    const onSubmit = vi.fn((event: React.FormEvent) => event.preventDefault())
    shown(<form onSubmit={onSubmit}><WriteBox voice={null} send={<WriteSend label="Send" onClick={onClick} data-page-send />}><WriteField aria-label="Message" /></WriteBox></form>)
    expect(fireEvent.keyDown(field(), { key: 'Enter', ctrlKey: true })).toBe(true)
    expect(onClick).not.toHaveBeenCalled()
    fireEvent.click(send())
    expect(onClick).toHaveBeenCalledTimes(1)
    expect(onSubmit).not.toHaveBeenCalled()
    expect(send()).toHaveAttribute('data-page-send')
  })

  it('tells the pointer more than the name of the button where the page has more to say', () => {
    const { rerender } = shown(<WriteSend label="Send" hint="Send (Ctrl Enter)" disabled />)
    expect(send()).toHaveAttribute('title', 'Send (Ctrl Enter)')
    expect(send()).toBeDisabled()
    rerender(<I18nProvider initial="en"><WriteSend label="Send" /></I18nProvider>)
    expect(send()).toHaveAttribute('title', 'Send')
  })
})
