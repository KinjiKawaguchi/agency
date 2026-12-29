import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import type { Served } from '../shared/lib/loading'

const arrival = vi.hoisted(() => ({ fails: true, served: 'same' as Served }))
vi.mock('./AccountMenu', () => ({
  get default() {
    if (arrival.fails) throw new Error('the menu did not arrive')
    return ({ label }: { label: string }) => <div role="dialog" aria-label={label} />
  },
}))
vi.mock('../shared/lib/loading/servedBuild', () => ({ servedBuild: () => Promise.resolve(arrival.served) }))

const original = window.location
const reload = vi.fn()

beforeEach(() => {
  arrival.fails = true
  reload.mockReset()
  Object.defineProperty(window, 'location', { configurable: true, value: { ...original, reload } })
})
afterEach(() => Object.defineProperty(window, 'location', { configurable: true, value: original }))

/** A name being written in the settings, and then a press on the person whose menu does not come. */
async function pressWhileWriting() {
  const user = userEvent.setup()
  const app = renderApp({ path: '/settings?item=node', enrolled: true })
  const list = within(await screen.findByRole('list', { name: 'Home nodes' }))
  await user.click(list.getByRole('button', { name: 'Rename this home node' }))
  await user.type(await list.findByLabelText('Name'), 'Personal')
  await user.click(await screen.findByRole('button', { name: 'Alice' }))
  return { user, list, history: app.history }
}
const notice = async (line: string) => (await screen.findByText(line)).closest('[role=alert]') as HTMLElement
const offered = (failed: HTMLElement) => within(failed).getAllByRole('button').map((button) => button.textContent)

it.each([
  ['same', 'This part could not be loaded.'],
  ['unreadable', 'This part could not be loaded.'],
  ['silent', 'Cannot connect to the home node.'],
] as const)('where the node is found %s, says "%s" and loads the menu in place, with what is being written left as it is', async (served, line) => {
  arrival.served = served
  const { user, list, history } = await pressWhileWriting()
  const failed = await notice(line)
  expect(offered(failed)).toEqual(['Load again'])
  arrival.fails = false
  await user.click(within(failed).getByRole('button', { name: 'Load again' }))
  expect(await screen.findByRole('dialog', { name: 'Alice' })).toBeInTheDocument()
  await waitFor(() => expect(screen.queryByText(line)).not.toBeInTheDocument())
  expect(list.getByLabelText('Name')).toHaveValue('Personal')
  expect(history.location.pathname).toBe('/settings')
  expect(reload).not.toHaveBeenCalled()
})

it.each(['same', 'unreadable'] as const)('where the node is found %s and the menu fails twice, offers the whole page with what that may cost, and reloads only at the press', async (served) => {
  arrival.served = served
  const { user } = await pressWhileWriting()
  await user.click(within(await notice('This part could not be loaded.')).getByRole('button', { name: 'Load again' }))
  const failed = await notice('Reloading may clear what you are typing.')
  expect(failed).toHaveTextContent('This part could not be loaded.')
  expect(failed).not.toHaveTextContent('A new version is installed.')
  expect(offered(failed)).toEqual(['Reload'])
  expect(reload).not.toHaveBeenCalled()
  await user.click(within(failed).getByRole('button', { name: 'Reload' }))
  expect(reload).toHaveBeenCalledTimes(1)
})

it('where nothing answers, only loads the menu in place however often it fails: the whole page would not come either', async () => {
  arrival.served = 'silent'
  const { user } = await pressWhileWriting()
  for (let tried = 1; tried <= 3; tried += 1) {
    const failed = await notice('Cannot connect to the home node.')
    expect(offered(failed)).toEqual(['Load again'])
    await user.click(within(failed).getByRole('button', { name: 'Load again' }))
  }
  expect(reload).not.toHaveBeenCalled()
})

it('where the node serves another build, says what a reload may cost and reloads only at the press', async () => {
  arrival.served = 'newer'
  const { user, list } = await pressWhileWriting()
  const failed = await notice('A new version is installed.')
  expect(failed).toHaveTextContent('Reloading may clear what you are typing.')
  expect(offered(failed)).toEqual(['Reload'])
  expect(reload).not.toHaveBeenCalled()
  expect(list.getByLabelText('Name')).toHaveValue('Personal')
  await user.click(within(failed).getByRole('button', { name: 'Reload' }))
  expect(reload).toHaveBeenCalledTimes(1)
})
