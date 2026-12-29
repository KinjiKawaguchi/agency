import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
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
