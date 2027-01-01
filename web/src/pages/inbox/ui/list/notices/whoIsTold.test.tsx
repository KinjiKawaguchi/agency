import { screen, waitFor } from '@testing-library/react'
import { createTestNode } from '@/test/testDevice'
import { renderApp } from '@/test/render'

// What the list asks of its notices, for an owner and for a member whom the node hosts.

const given = vi.hoisted(() => vi.fn())
vi.mock('./InboxNotices', () => ({
  InboxNotices: ({ hasNodes }: { hasNodes: boolean }) => {
    given(hasNodes)
    return null
  },
}))

beforeEach(() => given.mockClear())

it.each([
  ['the owner of the node', {}, true],
  ['no member whom it hosts', { guest: { member: 'dave', label: 'Dave' } }, false],
])('tells %s of the nodes that are behind', async (_who, options, hasNodes) => {
  renderApp({ path: '/desk', node: createTestNode(options), enrolled: true })
  await screen.findByRole('heading', { level: 1 })
  await waitFor(() => expect(given).toHaveBeenCalled())
  expect(new Set(given.mock.calls.flat())).toEqual(new Set([hasNodes]))
})
