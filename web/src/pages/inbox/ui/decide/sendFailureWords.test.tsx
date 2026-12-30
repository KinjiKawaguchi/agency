import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { DeviceList, TeamSnapshot } from '@/api/clientApi'
import { DEVICES_KEY } from '@/api/queries'
import { openDecide } from '@/test/inboxMenus'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const PROBE = 'the node’s own sentence, not ours'
const isDevices = (request: Request) => new URL(request.url, 'http://mock.local').pathname === '/api/devices'

/** The owner decides the first request while the node refuses to list the devices that sign for them: the one read the signing step needs. */
async function decideWhileNodeAnswers(status: number) {
  const user = userEvent.setup()
  const node = createTestNode()
  const client = createApiClient(async (request) => (isDevices(request) ? new Response(JSON.stringify({ error: PROBE }), { status }) : node.handle(request)))
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
  await user.click(screen.getByRole('button', { name: /^Decide with/ }))
}

describe('a decision that could not be signed because the node would not answer', () => {
  it.each([
    [403, 'Could not send. The node does not allow this.'],
    [404, 'Could not send. It is no longer there. Open the page again to check.'],
    [413, 'Could not send. This is too large for the node to take. Make it smaller.'],
    [409, `Could not send. The node did not accept it: “${PROBE}”`],
    [400, `Could not send. The node did not accept it: “${PROBE}”`],
    [422, 'Could not send. The node did not accept it.'],
    [503, 'Could not send. The node could not answer just now. Try again in a moment.'],
  ])('says what the node answered (%s) in our words, and its own sentence only for a refusal', async (status, words) => {
    await decideWhileNodeAnswers(status)
    expect(await screen.findByText(words)).toBeInTheDocument()
    if (status !== 400 && status !== 409) expect(document.body).not.toHaveTextContent(PROBE)
  })
})

it('queues an answer on the copy the home node can still read', async () => {
  const node = createTestNode({ outcome: 'queued' })
  const client = createApiClient(async (request) => {
    const response = await node.handle(request)
    if (!new URL(request.url).pathname.endsWith('/teams/app/view')) return response
    const snapshot = await response.json() as TeamSnapshot
    const at = new Date().toISOString()
    return Response.json({ ...snapshot, source: { kind: 'replica', fetchedAt: at, triedAt: at, error: 'The team’s node could not be reached.' } })
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  const user = userEvent.setup()
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  expect(await screen.findByText('Waiting for the team')).toBeVisible()
  expect(node.decisions()).toMatchObject([{ choice: 'approve' }])
})

it('checks the request after the device list arrives and keeps the draft', async () => {
  const user = userEvent.setup()
  const node = createTestNode()
  let releaseDevices: () => void = () => undefined
  const devices = new Promise<void>((resolve) => { releaseDevices = resolve })
  let isChecking = false
  let hasChanged = false
  let posts = 0
  const client = createApiClient(async (request) => {
    const path = new URL(request.url).pathname
    if (path.endsWith('/envelopes') && request.method === 'POST') posts += 1
    if (isDevices(request) && isChecking) await devices
    if (hasChanged && path.endsWith('/teams/app/view')) {
      const snapshot = await (await node.handle(request)).json() as TeamSnapshot
      const requests = snapshot.view.requests.map((item) => item.id === 'r-20261124-113000-c3d4' ? { ...item, title: 'A revised proposal' } : item)
      return Response.json({ ...snapshot, view: { ...snapshot.view, requests } })
    }
    return node.handle(request)
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  const note = screen.getByRole('textbox', { name: /^Comment/ })
  await user.type(note, 'First note. ')
  isChecking = true
  const query = currentQueryClient()
  query.setQueryData<DeviceList>(DEVICES_KEY, (value) => value, { updatedAt: Date.now() - 6_000 })
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  await waitFor(() => expect(query.isFetching({ queryKey: DEVICES_KEY })).toBe(1))
  await user.type((await openDecide()).getByRole('textbox', { name: /^Comment/ }), 'More words.')
  hasChanged = true
  releaseDevices()

  expect(await screen.findByText('The request has changed. Read it again before sending.')).toBeVisible()
  expect(await screen.findByRole('heading', { name: 'A revised proposal' })).toBeVisible()
  expect((await openDecide()).getByRole('textbox', { name: /^Comment/ })).toHaveValue('First note. More words.')
  expect(posts).toBe(0)
})
