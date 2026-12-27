import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const asked = vi.hoisted(() => vi.fn())
vi.mock('./AccountMenu', () => {
  asked()
  throw new Error('the menu did not arrive')
})

it('leads to the account’s row of the settings where the menu cannot be fetched, once for each press', async () => {
  const user = userEvent.setup()
  const { history } = renderApp({ path: '/desk', node: createTestNode({ chart: 'sample' }), enrolled: true })
  const address = () => history.location.pathname + history.location.search
  // In the menu's foot: the chart has a button of the same name.
  const press = async () => {
    const foot = await waitFor(() => document.querySelector<HTMLElement>('[data-slot=sidebar-footer]') ?? Promise.reject(new Error('no foot yet')))
    await user.click(await within(foot).findByRole('button', { name: 'Alice' }))
  }
  await press()
  await waitFor(() => expect(address()).toBe('/settings?item=account'))
  expect(asked).toHaveBeenCalled()
  // The failure is over with the press: another page opens, and stays open.
  await user.click(screen.getByRole('link', { name: 'Organization' }))
  expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
  expect(address()).toBe('/org')
  await press()
  await waitFor(() => expect(address()).toBe('/settings?item=account'))
})
