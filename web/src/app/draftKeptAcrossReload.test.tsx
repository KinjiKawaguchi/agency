import { act, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// The settings' files never come, and the node is found to serve another build.
vi.mock('@/pages/settings/ui/SettingsPage', () => ({
  get SettingsPage(): never {
    throw new Error('the settings did not arrive')
  },
}))
vi.mock('@/shared/lib/loading/servedBuild', () => ({ servedBuild: () => Promise.resolve('newer') }))

const original = window.location
afterEach(() => {
  Object.defineProperty(window, 'location', { configurable: true, value: original })
  vi.restoreAllMocks()
  window.sessionStorage.clear()
})

const WAITS = 'What you chose or wrote here is not sent yet.'

/** This browser keeps that the comments were open, so the words are in view again with no press. Once the comments are closed, their button says that a draft waits there. */
const seeCommentWaits = async () => {
  const user = userEvent.setup()
  expect(await screen.findByRole('textbox', { name: 'Comment' })).toHaveValue('Start next week.')
  const button = screen.getByRole('button', { name: 'Add a comment' })
  expect(button).not.toHaveAccessibleDescription(WAITS)
  await user.click(button)
  expect(button).toHaveAccessibleDescription(WAITS)
}

it.each([
  { name: 'a comment on a request', path: PROPOSAL_OPEN, field: async () => (await openComments()).getByRole('textbox', { name: 'Comment' }), seeWaits: seeCommentWaits },
  { name: 'a message in a conversation', path: '/talk/acme/app/lead', field: () => screen.findByRole('textbox', { name: 'Message to Lead' }), seeWaits: undefined },
])('keeps what was written in $name through the reload that a new version offers', async ({ path, field, seeWaits }) => {
  vi.spyOn(console, 'error').mockImplementation(() => undefined)
  const reload = vi.fn()
  Object.defineProperty(window, 'location', { configurable: true, value: { ...original, reload } })
  const user = userEvent.setup()
  const open = () => renderApp({ path, node: createTestNode({ conversations: true }), enrolled: true })
  const first = open()
  await user.type(await field(), 'Start next week.')
  await act(async () => first.history.push('/settings'))
  expect(await screen.findByText('A new version is installed.')).toBeInTheDocument()
  await user.click(screen.getByRole('button', { name: 'Reload' }))
  expect(reload).toHaveBeenCalledTimes(1)
  // What the reload does: everything the tab held in memory goes.
  first.unmount()
  open()
  await seeWaits?.()
  expect(await field()).toHaveValue('Start next week.')
})
