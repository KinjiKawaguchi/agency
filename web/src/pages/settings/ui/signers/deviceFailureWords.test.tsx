import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { createApiClient } from '@/api/client'
import { createMockNode } from '@/mock/node'
import { memoryKeyStore, refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { deviceIdOf } from '@/shared/public-key'

// What the devices screen says when the node did not take a change of devices: the screen's sentence, then what happened in the app's words by the status, and the
// node's own reason only where it refused the change for one (400, 409). A probe sentence of the node is on no screen otherwise: not in the text, an aria-label or a title.

const PROBE = 'Only the owner of this team sets it.'
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isWrite = (request: Request, path: string) => request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname === path

const everythingSaid = (): string =>
  [document.body.textContent ?? '', ...Array.from(document.querySelectorAll('[aria-label],[title]')).flatMap((element) => [element.getAttribute('aria-label') ?? '', element.getAttribute('title') ?? ''])].join('\n')

type Answer = () => Response | Promise<Response>

const WORDS = {
  unreachable: 'The node cannot be reached. Try again in a moment.',
  forbidden: 'The node does not allow this.',
  gone: 'It is no longer there. Open the page again to check.',
  tooLarge: 'This is too large for the node to take. Make it smaller.',
  busy: 'The node is limiting how fast it takes this. Wait a moment, then try again.',
  notAccepted: 'The node did not accept it.',
  couldNotAnswer: 'The node could not answer just now. Try again in a moment.',
}

/** Each answer of the node, what the line says after the screen's sentence, and whether it leaves a change that was sent with no answer of what became of it. */
const ANSWERS: ReadonlyArray<[string, Answer, string, boolean]> = [
  ['no answer', () => Promise.reject(new TypeError(PROBE)), WORDS.unreachable, true],
  ['403', () => json({ error: PROBE }, 403), WORDS.forbidden, false],
  ['404', () => json({ error: PROBE }, 404), WORDS.gone, false],
  ['413', () => json({ error: PROBE }, 413), WORDS.tooLarge, false],
  ['429', () => json({ error: PROBE }, 429), WORDS.busy, false],
  ['422', () => json({ error: PROBE }, 422), WORDS.notAccepted, false],
  ['408', () => json({ error: PROBE }, 408), WORDS.couldNotAnswer, true],
  ['425', () => json({ error: PROBE }, 425), WORDS.couldNotAnswer, true],
  ['500', () => json({ error: PROBE }, 500), WORDS.couldNotAnswer, true],
  ['503', () => json({ error: PROBE }, 503), WORDS.couldNotAnswer, true],
]

/** What a removal says when its answer did not come and the list read again still has the device: not a failure, since the change may have been written. */
const REMOVAL_NOT_KNOWN = 'The home node did not answer. The list shows the devices as they are now.'

/** This browser asks the node to add it, and the node answers the ask as `answer` says. */
async function ask(answer: Answer, locale: 'en' | 'ja' = 'en'): Promise<void> {
  const node = createMockNode()
  const client = createApiClient(async (request) => (isWrite(request, '/api/devices/requests') ? answer() : node.handle(request)))
  renderApp({ path: '/devices', node, client, keyStore: memoryKeyStore(), locale })
  await userEvent.setup().click(await screen.findByRole('button', { name: locale === 'ja' ? '登録をリクエスト' : 'Request registration' }))
}

/** Another device asks to be added, and this one approves it; the node answers the change as `answer` says. */
async function approve(answer: Answer, locale: 'en' | 'ja' = 'en'): Promise<void> {
  const node = createTestNode()
  const client = createApiClient(async (request) => (isWrite(request, '/api/devices/changes') ? answer() : node.handle(request)))
  renderApp({ path: '/devices', node, client, enrolled: true, locale })
  const tablet = await deviceKeyOf(await generateKeyPair())
  await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Tablet', publicKey: tablet.publicKey })
  await refreshQueries()
  const button = await screen.findByRole('button', { name: locale === 'ja' ? 'コードが一致したので承認する' : 'The codes match: approve it' })
  await waitFor(() => expect(button).toBeEnabled())
  await userEvent.setup().click(button)
}

/** This device removes the other one of the account; the node answers the change as `answer` says. */
async function remove(answer: Answer, locale: 'en' | 'ja' = 'en'): Promise<void> {
  const other = await deviceKeyOf(await generateKeyPair())
  const node = createTestNode({ devices: [{ id: deviceIdOf(other.pairingCode), label: 'Work laptop', publicKey: other.publicKey }] })
  const client = createApiClient(async (request) => (isWrite(request, '/api/devices/changes') ? answer() : node.handle(request)))
  renderApp({ path: '/devices', node, client, enrolled: true, locale })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: locale === 'ja' ? 'Work laptopの登録を解除' : 'Remove Work laptop' }))
  const button = await screen.findByRole('button', { name: locale === 'ja' ? '登録を解除' : 'Remove' })
  await waitFor(() => expect(button).toBeEnabled())
  await user.click(button)
}

/** Each write, the screen's sentence for its failure, and what it says instead when the answer to a change it sent was lost (none: it is said as a failure). */
const WRITES: ReadonlyArray<[string, (answer: Answer) => Promise<void>, string, string | undefined]> = [
  ['asking to add this device', ask, 'Could not ask the node.', undefined],
  ['approving another device', approve, 'Could not add the device.', undefined],
  ['removing a device', remove, 'Could not remove the device.', REMOVAL_NOT_KNOWN],
]

async function expectFailure(write: typeof approve, message: string) {
  if (write === approve) {
    await waitFor(() => expect(document.querySelector('.signers-card [role="alert"].signers-error')).toHaveTextContent(message))
    return
  }
  expect(await screen.findByText(message)).toBeInTheDocument()
}

describe.each(WRITES)('what the devices screen says when %s failed', (_name, write, head, lostSays) => {
  it.each(ANSWERS)('says what the node answered in the app’s words (%s), and nothing of its own', async (_status, answer, words, isLost) => {
    await write(answer)
    const said = isLost && lostSays !== undefined ? lostSays : `${head} ${words}`
    await expectFailure(write, said)
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it.each([400, 409])('says the node’s reason, quoted, when it refused the change with a %s', async (status) => {
    await write(() => json({ error: PROBE }, status))
    await expectFailure(write, `${head} The node did not accept it: “${PROBE}”`)
  })

  it('says only that the node did not accept it when a refusal came with no reason', async () => {
    await write(() => json({ error: '' }, 409))
    await expectFailure(write, `${head} ${WORDS.notAccepted}`)
  })
})

describe('the same in Japanese', () => {
  it.each([
    ['asking to add this device', ask, 'ノードにリクエストできませんでした。ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。'],
    ['approving another device', approve, 'ブラウザやアプリを登録できませんでした。ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。'],
    ['removing a device', remove, 'ホームノードの返事が届きませんでした。この一覧は、いまの状態を示しています。'],
  ] as const)('says it in Japanese when %s failed, and the node’s English nowhere', async (_name, write, said) => {
    await write(() => json({ error: PROBE }, 503), 'ja')
    await expectFailure(write, said)
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('quotes a refusal’s reason in corner brackets', async () => {
    await remove(() => json({ error: PROBE }, 400), 'ja')
    expect(await screen.findByText(`ブラウザやアプリの登録を解除できませんでした。ノードが受け付けませんでした: 「${PROBE}」`)).toBeInTheDocument()
  })
})
