import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { Choice } from './choice'

const options = [
  { value: 'auto', word: 'Auto' },
  { value: 'light', word: 'Light' },
  { value: 'dark', word: 'Dark' },
] as const
type Theme = (typeof options)[number]['value']

function Sample({ onChange, disabled }: { onChange: (value: Theme) => void; disabled?: boolean }) {
  const [value, setValue] = useState<Theme>('auto')
  return <Choice label="Theme" options={options} value={value} disabled={disabled} onChange={(next) => { setValue(next); onChange(next) }} />
}
const pressed = () => screen.getAllByRole('button', { pressed: true }).map((button) => button.textContent)

describe('Choice', () => {
  it('is a named group with the chosen value pressed', () => {
    render(<Sample onChange={vi.fn()} />)
    expect(screen.getByRole('group', { name: 'Theme' })).toBeInTheDocument()
    expect(pressed()).toEqual(['Auto'])
  })

  it('changes to the value that is pressed', async () => {
    const onChange = vi.fn()
    render(<Sample onChange={onChange} />)
    await userEvent.click(screen.getByRole('button', { name: 'Dark' }))
    expect(onChange.mock.calls).toEqual([['dark']])
    expect(pressed()).toEqual(['Dark'])
  })

  it('keeps the chosen value when it is pressed again', async () => {
    const onChange = vi.fn()
    render(<Sample onChange={onChange} />)
    await userEvent.click(screen.getByRole('button', { name: 'Auto' }))
    expect(onChange).not.toHaveBeenCalled()
    expect(pressed()).toEqual(['Auto'])
  })

  it('goes from one value to the next with the arrow keys', async () => {
    const onChange = vi.fn()
    render(<Sample onChange={onChange} />)
    await userEvent.tab()
    await userEvent.keyboard('{ArrowRight}{Enter}')
    expect(onChange.mock.calls).toEqual([['light']])
  })

  it('changes nothing while it is disabled', async () => {
    const onChange = vi.fn()
    render(<Sample onChange={onChange} disabled />)
    await userEvent.click(screen.getByRole('button', { name: 'Dark' }))
    expect(onChange).not.toHaveBeenCalled()
  })

  it('moves the mark to the chosen value', async () => {
    const left = vi.spyOn(HTMLElement.prototype, 'offsetLeft', 'get').mockImplementation(function (this: HTMLElement) { return this.textContent === 'Dark' ? 120 : 0 })
    const width = vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(60)
    const { container } = render(<Sample onChange={vi.fn()} />)
    const line = () => container.querySelector<HTMLElement>('[data-slot=choice-mark]')!.style
    expect(line().width).toBe('60px')
    const before = line().getPropertyValue('translate')
    await userEvent.click(screen.getByRole('button', { name: 'Dark' }))
    expect([before, line().getPropertyValue('translate')]).toEqual(['0px', '120px'])
    left.mockRestore()
    width.mockRestore()
  })
})
