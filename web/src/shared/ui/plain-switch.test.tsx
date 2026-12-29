import { cleanup, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { PlainSwitch } from './plain-switch'
import { Switch } from './switch'

const classesOf = (element: Element): string[] => (element.getAttribute('class') ?? '').split(' ').toSorted()
const thumbOf = (one: Element): Element => one.querySelector('[data-slot=switch-thumb]') as Element
const stateOf = (one: Element) => ['data-size', 'data-checked', 'data-unchecked', 'aria-checked'].map((name) => one.getAttribute(name))

describe('the light switch', () => {
  it.each([true, false])('is drawn as the switch of the other pages is (on: %s)', (isOn) => {
    render(<Switch aria-label="Uptime" checked={isOn} />)
    const other = screen.getByRole('switch')
    const [look, thumb, state] = [classesOf(other), classesOf(thumbOf(other)), stateOf(other)]
    cleanup()
    render(<PlainSwitch aria-label="Uptime" isOn={isOn} onPress={() => undefined} />)
    const own = screen.getByRole('switch', { name: 'Uptime' })
    // A button has room inside by itself, which the other, a span, has not.
    expect(classesOf(own)).toEqual([...look, 'p-0'].toSorted())
    expect(classesOf(thumbOf(own))).toEqual(thumb)
    expect(stateOf(own)).toEqual(state)
    expect(thumbOf(own).hasAttribute('data-checked')).toBe(isOn)
    expect(thumbOf(own).hasAttribute('data-unchecked')).toBe(!isOn)
  })

  it('says each press, by the pointer and by the keys, and stays as it was told to stand', async () => {
    const onPress = vi.fn()
    render(<PlainSwitch aria-label="Uptime" isOn={false} onPress={onPress} />)
    await userEvent.click(screen.getByRole('switch'))
    await userEvent.keyboard(' ')
    await userEvent.keyboard('{Enter}')
    expect(onPress).toHaveBeenCalledTimes(3)
    expect(screen.getByRole('switch')).not.toBeChecked()
  })

  it('takes no press while it is busy, says so, and keeps the focus', async () => {
    const onPress = vi.fn()
    render(<PlainSwitch aria-label="Uptime" isOn isBusy onPress={onPress} />)
    const own = screen.getByRole('switch')
    await userEvent.click(own)
    await userEvent.keyboard(' ')
    expect(onPress).not.toHaveBeenCalled()
    expect(own).toHaveFocus()
    expect(own).toHaveAttribute('aria-busy', 'true')
    expect(own).toHaveAttribute('aria-readonly', 'true')
  })
})
