import { fireEvent, render, screen } from '@testing-library/react'
import { useTextAtPress } from './useTextAtPress'

it.each(['pointer after cancel', 'keyboard'] as const)('takes the current field text for a %s click', (source) => {
  const submit = vi.fn()
  const Send = ({ text }: { text: string }) => {
    const { textAtClick, ...press } = useTextAtPress(text)
    return <button type="button" {...press} onClick={(event) => submit(textAtClick(event))}>Send</button>
  }
  const view = render(<Send text="First text" />)
  const button = screen.getByRole('button', { name: 'Send' })
  fireEvent.pointerDown(button, { button: 0 })
  view.rerender(<Send text="Current text" />)
  if (source === 'pointer after cancel') fireEvent.pointerCancel(button)
  fireEvent.click(button, { detail: source === 'keyboard' ? 0 : 1 })
  expect(submit).toHaveBeenCalledExactlyOnceWith('Current text')
})
