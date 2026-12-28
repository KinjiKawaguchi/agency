import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import sample from '../../../../../../testdata/conversation.client.sample.json'

const arrival = vi.hoisted(() => ({ fails: true }))
vi.mock('./CustodySheet', () => ({
  get CustodySheet() {
    if (arrival.fails) throw new Error('the sheet did not arrive')
    return () => <div role="dialog" aria-label="the sheet" />
  },
}))
vi.mock('@/shared/lib/loading/servedBuild', () => ({ servedBuild: () => Promise.resolve('same') }))

const json = (body: unknown): Response => new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } })

it('says that the sheet of "How to fix" did not come only once it was pressed, and opens it at the next try', async () => {
  const entry = { kind: 'message', id: 'a0b1c2d3e4f5061728394a5b6c7d8e9f', at: '2026-11-29T08:00:00Z', text: 'Who is on call?', state: 'refused', reason: 'this device cannot write to agents: its key is not kept as this team takes' }
  const node = createTestNode({ conversations: true })
  const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/conversations/lead') ? json({ ...sample, entries: [entry] }) : node.handle(request)))
  renderApp({ path: '/talk/acme/app/lead', node, client, enrolled: true })
  const user = userEvent.setup()
  const press = await screen.findByRole('button', { name: 'How to fix' })
  await user.hover(press)
  expect(screen.queryByText('This part could not be loaded.')).not.toBeInTheDocument()
  await user.click(press)
  const failed = (await screen.findByText('This part could not be loaded.')).closest('[role=alert]') as HTMLElement
  arrival.fails = false
  await user.click(within(failed).getByRole('button', { name: 'Load again' }))
  expect(await screen.findByRole('dialog', { name: 'the sheet' })).toBeInTheDocument()
  await waitFor(() => expect(screen.queryByText('This part could not be loaded.')).not.toBeInTheDocument())
})
