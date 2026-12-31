import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView } from '@/api/teamview'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const at = '2026-11-24T11:00:00Z'
const id = 'r-20261124-113000-c3d4'
const title = 'Add a second frontend agent'
const viewer = () => userEvent.setup()
const open = (options: Parameters<typeof createTestNode>[0]) => renderApp({ path: '/desk', node: createTestNode({ requestHolds: true, view: sampleTeamView, ...options }) })

it('keeps held requests in their own folded group with a time and no clock button', async () => {
  const user = viewer()
  open({ held: { [id]: { at, until: at } } })
  const group = await screen.findByRole('button', { name: /^On hold/ })
  expect(group).toHaveAttribute('aria-expanded', 'false')
  expect(screen.queryByRole('option', { name: new RegExp(title) })).toBeNull()
  await user.click(group)
  const held = within(screen.getByRole('listbox', { name: 'On hold' }))
  expect(held.getByText(title)).toBeVisible()
  expect(held.getByText(/^On hold until/)).toBeVisible()
  expect(held.queryByRole('button', { name: /^Put off/ })).toBeNull()
})

it.each([true, false])('reports an unread reply on its folded group and row only when the node marks it %s', async (isUnread) => {
  const user = viewer()
  open({ inTalk: { [id]: { isUnread, ...(isUnread ? { repliedAt: at } : {}) } } })
  const group = await screen.findByRole('button', { name: /^In talk/ })
  expect(group).toHaveAttribute('aria-expanded', 'false')
  expect(Boolean(within(group).queryByText('New reply'))).toBe(isUnread)
  await user.click(group)
  const talk = within(screen.getByRole('listbox', { name: 'In talk' }))
  expect(talk.getByText(title)).toBeVisible()
  expect(talk.getByText(isUnread ? 'New reply' : 'Waiting for a reply')).toBeVisible()
  expect(screen.queryByRole('button', { name: /^On hold/ })).toBeNull()
})

it('opens a folded group during a search and folds it back when cleared', async () => {
  const user = viewer()
  open({ held: { [id]: { at } } })
  const group = await screen.findByRole('button', { name: /^On hold/ })
  const search = await screen.findByRole('searchbox')
  await user.type(search, 'second')
  expect(group).toHaveAttribute('aria-expanded', 'true')
  expect(screen.getByRole('listbox', { name: 'On hold' })).toBeVisible()
  await user.clear(search)
  expect(group).toHaveAttribute('aria-expanded', 'false')
})

it('marks a request whose proposal changed on its row in the inbox, and no other', async () => {
  open({ changed: [id] })
  const row = await screen.findByRole('option', { name: new RegExp(title) })
  expect(await within(row).findByText('Changed')).toBeVisible()
  expect(screen.getAllByRole('option').length).toBeGreaterThan(1)
  expect(screen.getAllByText('Changed')).toHaveLength(1)
  expect(screen.queryByRole('button', { name: /^(On hold|In talk)/ })).toBeNull()
})
