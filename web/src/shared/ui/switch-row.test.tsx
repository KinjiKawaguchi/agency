import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { SwitchRow } from './switch-row'

function Sample({ onChange, note, disabled }: { onChange: (checked: boolean) => void; note?: string; disabled?: boolean }) {
  const [checked, setChecked] = useState(false)
  return <SwitchRow label="Notices" note={note} checked={checked} disabled={disabled} onChange={(next) => { setChecked(next); onChange(next) }} />
}

describe('SwitchRow', () => {
  it('is a switch named by its words and described by its note', () => {
    render(<Sample onChange={vi.fn()} note="Nothing is sent." />)
    const control = screen.getByRole('switch', { name: 'Notices' })
    expect(control).not.toBeChecked()
    expect(control).toHaveAccessibleDescription('Nothing is sent.')
  })

  it('has no description without a note', () => {
    render(<Sample onChange={vi.fn()} />)
    expect(screen.getByRole('switch')).not.toHaveAttribute('aria-describedby')
  })

  it('turns on and off by a press on it, on its words, and by the space key', async () => {
    const onChange = vi.fn()
    render(<Sample onChange={onChange} />)
    await userEvent.click(screen.getByRole('switch'))
    expect(screen.getByRole('switch')).toBeChecked()
    await userEvent.click(screen.getByText('Notices'))
    expect(screen.getByRole('switch')).not.toBeChecked()
    screen.getByRole('switch').focus()
    await userEvent.keyboard(' ')
    expect(onChange.mock.calls).toEqual([[true], [false], [true]])
  })

  it('changes nothing while it is disabled', async () => {
    const onChange = vi.fn()
    render(<Sample onChange={onChange} disabled />)
    await userEvent.click(screen.getByRole('switch'))
    await userEvent.click(screen.getByText('Notices'))
    expect(onChange).not.toHaveBeenCalled()
  })
})
