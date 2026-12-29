import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const show = () => renderApp({ path: '/settings?item=look', node: createTestNode({}), enrolled: true })

describe('the display, in the settings', () => {
  beforeEach(() => window.localStorage.clear())

  it('changes the theme and the language, one of each', async () => {
    show()
    const theme = within(await screen.findByRole('group', { name: 'Theme' }))
    await userEvent.click(theme.getByRole('button', { name: 'Dark' }))
    expect(theme.getAllByRole('button', { pressed: true }).map((button) => button.textContent)).toEqual(['Dark'])
    await userEvent.click(within(screen.getByRole('group', { name: 'Language' })).getByRole('button', { name: '日本語' }))
    expect(await screen.findByRole('group', { name: '言語' })).toBeInTheDocument()
  })
})
