import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

const arrival = vi.hoisted(() => ({ fails: true }))
vi.mock('./AccountMenu', () => ({
  get default() {
    if (arrival.fails) throw new Error('the menu did not arrive')
    return ({ label }: { label: string }) => <div role="dialog" aria-label={label} />
  },
}))

it('says that the menu of the person could not be loaded, with a way to load the page again, and the next press tries again', async () => {
  const user = userEvent.setup()
  const { history } = renderApp({ path: '/desk', enrolled: true })
  const name = await screen.findByRole('button', { name: 'Alice' })
  await user.click(name)
  const failed = (await screen.findByText(/could not be loaded/)).closest('[role=alert]') as HTMLElement
  expect(failed.querySelector('button')).toHaveTextContent('Reload')
  expect(history.location.pathname).toBe('/desk')
  arrival.fails = false
  await user.click(name)
  expect(await screen.findByRole('dialog', { name: 'Alice' })).toBeInTheDocument()
  await waitFor(() => expect(screen.queryByText(/could not be loaded/)).not.toBeInTheDocument())
})
