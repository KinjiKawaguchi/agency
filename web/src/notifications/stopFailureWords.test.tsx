import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

// What the card of where notices are sent says when the node did not stop them: its sentence, then what happened in the app's words by the status, and the node's
// own reason only where it refused for one (400, 409). A probe sentence of the node is on no screen otherwise: not in the text, an aria-label or a title.

const PROBE = 'Only the owner of this team sets it.'
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isStop = (request: Request) => request.method === 'DELETE' && new URL(request.url, 'http://mock.local').pathname.startsWith('/api/push/tokens/')

const everythingSaid = (): string =>
  [document.body.textContent ?? '', ...Array.from(document.querySelectorAll('[aria-label],[title]')).flatMap((element) => [element.getAttribute('aria-label') ?? '', element.getAttribute('title') ?? ''])].join('\n')

/** An app registered for notices, which the person stops; the node answers the stop as `answer` says. */
async function stop(answer: () => Response | Promise<Response>, locale: 'en' | 'ja' = 'en'): Promise<void> {
  const node = createTestNode({ webPush: true })
  await createApiClient((request) => node.handle(request)).registerPushToken({ token: 'cd'.repeat(32), environment: 'production', label: 'Old iPad' })
  const client = createApiClient(async (request) => (isStop(request) ? answer() : node.handle(request)))
  renderApp({ path: '/settings?item=notices', node, client, enrolled: true, locale })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: locale === 'ja' ? 'Old iPadへの通知を止める' : 'Stop notices to Old iPad' }))
  const panel = within(await screen.findByRole('group', { name: locale === 'ja' ? 'Old iPadへの通知を止めますか?' : 'Stop notices to Old iPad?' }))
  const button = panel.getByRole('button', { name: locale === 'ja' ? '通知を止める' : 'Stop notices' })
  await waitFor(() => expect(button).toBeEnabled())
  await user.click(button)
}

describe('what the card says when notices could not be stopped', () => {
  it.each([
    ['no answer', () => Promise.reject(new TypeError(PROBE)), 'The node cannot be reached. Try again in a moment.'],
    ['403', () => json({ error: PROBE }, 403), 'The node does not allow this.'],
    ['404', () => json({ error: PROBE }, 404), 'It is no longer there. Open the page again to check.'],
    ['413', () => json({ error: PROBE }, 413), 'This is too large for the node to take. Make it smaller.'],
    ['429', () => json({ error: PROBE }, 429), 'The node is limiting how fast it takes this. Wait a moment, then try again.'],
    ['422', () => json({ error: PROBE }, 422), 'The node did not accept it.'],
    ['408', () => json({ error: PROBE }, 408), 'The node could not answer just now. Try again in a moment.'],
    ['425', () => json({ error: PROBE }, 425), 'The node could not answer just now. Try again in a moment.'],
    ['500', () => json({ error: PROBE }, 500), 'The node could not answer just now. Try again in a moment.'],
    ['503', () => json({ error: PROBE }, 503), 'The node could not answer just now. Try again in a moment.'],
  ] as const)('says what the node answered in the app’s words (%s), and nothing of its own', async (_status, answer, words) => {
    await stop(answer)
    expect(await screen.findByText(`Could not stop the notices. ${words}`)).toBeInTheDocument()
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it.each([400, 409])('says the node’s reason, quoted, when it refused with a %s', async (status) => {
    await stop(() => json({ error: PROBE }, status))
    expect(await screen.findByText(`Could not stop the notices. The node did not accept it: “${PROBE}”`)).toBeInTheDocument()
  })

  it('says it in Japanese, and the node’s English only as the quoted reason of a refusal', async () => {
    await stop(() => json({ error: PROBE }, 503), 'ja')
    expect(await screen.findByText('通知を止められませんでした。ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。')).toBeInTheDocument()
    expect(everythingSaid()).not.toContain(PROBE)
  })
})
