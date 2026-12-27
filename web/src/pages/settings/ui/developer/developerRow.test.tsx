import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const show = () => renderApp({ path: '/settings?item=developer', node: createTestNode({}), enrolled: true })
const theSwitch = () => screen.findByRole('switch', { name: 'Turn on developer features' })
const looks = () => screen.queryByRole('radiogroup', { name: 'Look of the buttons that pick one' })
const picked = () => within(screen.getByRole('radiogroup')).getByRole('radio', { checked: true })

describe('the page for developers, in the settings', () => {
  beforeEach(() => window.localStorage.clear())

  it('is off at first and offers nothing to try', async () => {
    show()
    expect(await theSwitch()).not.toBeChecked()
    expect(looks()).toBeNull()
    expect(screen.getByRole('button', { name: /^Developer/ })).toHaveTextContent('Off')
  })

  it('offers the looks of the choices once it is on, and keeps the one that is picked', async () => {
    show()
    await userEvent.click(await theSwitch())
    expect(screen.getByRole('button', { name: /^Developer/ })).toHaveTextContent('On')
    expect(within(screen.getByRole('radiogroup')).getAllByRole('radio')).toHaveLength(6)
    expect(picked()).toHaveAccessibleName('White thumb')
    await userEvent.click(screen.getByRole('radio', { name: 'Black thumb' }))
    expect(picked()).toHaveAccessibleName('Black thumb')
    expect(window.localStorage.getItem('agency.trial.choice')).toBe('ink')
  })

  it('shows each look as it looks, whichever is in use', async () => {
    show()
    await userEvent.click(await theSwitch())
    const pictures = [...screen.getByRole('radiogroup').querySelectorAll('[data-slot=toggle-group]')].map((one) => one.className)
    expect(pictures).toHaveLength(6)
    expect(new Set(pictures).size).toBe(6)
  })

  it('moves the picture of the look that is picked on by one value, and no other', async () => {
    show()
    await userEvent.click(await theSwitch())
    const chosen = () => [...screen.getByRole('radiogroup').querySelectorAll('[aria-pressed=true]')].map((one) => one.textContent)
    await userEvent.click(screen.getByRole('radio', { name: 'Underline' }))
    expect(chosen()).toEqual(['1 day', '7 days', '1 day', '1 day', '1 day', '1 day'])
  })

  it('brings back the usual look when it is turned off', async () => {
    show()
    await userEvent.click(await theSwitch())
    await userEvent.click(screen.getByRole('radio', { name: 'Black thumb' }))
    await userEvent.click(await theSwitch())
    expect(looks()).toBeNull()
    await userEvent.click(await theSwitch())
    expect(picked()).toHaveAccessibleName('White thumb')
  })
})
