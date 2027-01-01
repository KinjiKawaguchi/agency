import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { playPopovers } from '@/test/popovers'
import { renderApp } from '@/test/render'
import { createTestNode, testKeyStore } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { HELD_MS } from './useHeldBack'

beforeAll(() => warmInbox())
beforeEach(() => {
  playPopovers()
  vi.useFakeTimers({ shouldAdvanceTime: true })
})
afterEach(() => vi.useRealTimers())

const run = async () => within(await screen.findByRole('dialog', { name: 'One by one' }))
const titleOf = async () => (await (await run()).findByRole('heading', { level: 2 })).textContent
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

it('opens each of three waiting requests in turn by skipping, after the answer to the first did not go out', async () => {
  const node = createTestNode()
  const handle = node.handle.bind(node)
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
  let isDown = false
  vi.spyOn(node, 'handle').mockImplementation(async (request) => (isDown && new URL(request.url).pathname === '/api/devices' ? new Response('{"error":"down"}', { status: 500, headers: { 'content-type': 'application/json' } }) : handle(request)))
  renderApp({ path: '/desk', node, keyStore: testKeyStore() })
  await user.click(await screen.findByRole('button', { name: 'One by one' }))
  const first = await titleOf()
  isDown = true
  // The device cannot be read, so the answer cannot be signed: its request waits again.
  await user.click((await (await run()).findAllByRole('button', { name: /^1/ }))[0]!)
  await pass(300 + HELD_MS)
  await waitFor(async () => expect(await titleOf()).not.toBe(first))
  await (await run()).findByText(/could not be sent/)
  const seen: (string | null)[] = []
  for (let turn = 0; turn < 3; turn += 1) {
    seen.push(await titleOf())
    await user.click(await (await run()).findByRole('button', { name: /^Skip/ }))
  }
  expect(seen).toContain(first)
  expect(new Set(seen).size).toBe(3)
  expect(await titleOf()).toBe(seen[0])
})
