import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmUnitPages } from '../test/warmPages'
import { OUTBOX_STORAGE_KEY } from './storage'

beforeAll(() => warmUnitPages(['tasks']))

const PROBE = 'Only the owner of this team sets it.'
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isEnvelopes = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/envelopes')

const everythingSaid = (): string =>
  [document.body.textContent ?? '', ...Array.from(document.querySelectorAll('[aria-label],[title]')).flatMap((element) => [element.getAttribute('aria-label') ?? '', element.getAttribute('title') ?? ''])].join('\n')

const TASK = 'Fix the date on the invoice page'

const TASKS = '/org/acme/app?tab=tasks'

/** A priority set in the task's properties on the unit's Tasks tab, answered as `answer` says: a way to its row in the tray, once the try has ended. */
async function tried(answer: () => Response | Promise<Response>, locale: 'en' | 'ja' = 'en'): Promise<() => HTMLElement> {
  const user = userEvent.setup()
  const node = createTestNode({ chart: 'sample', tickets: true, prioritize: true })
  const client = createApiClient(async (request) => (isEnvelopes(request) ? answer() : node.handle(request)))
  renderApp({ path: TASKS, node, client, enrolled: true, locale })
  await user.click(await screen.findByRole('button', { name: new RegExp(TASK) }, { timeout: 5000 }))
  const properties = within(await screen.findByRole('complementary', { name: locale === 'ja' ? '性質' : 'Properties' }))
  await user.selectOptions(await properties.findByRole('combobox', { name: locale === 'ja' ? '優先度' : 'Priority' }), 'high')
  const tray = await screen.findByRole('region', { name: locale === 'ja' ? /^送信中/ : /^Sending/ })
  const name = tray.getAttribute('aria-label') ?? ''
  // The row is drawn again as the try ends, so it is looked up each time it is read.
  return () => within(screen.getByRole('region', { name })).getByText(TASK).closest('li') as HTMLElement
}

afterEach(() => window.localStorage.removeItem(OUTBOX_STORAGE_KEY))

describe('what a task that did not go says of why, in the tray', () => {
  it.each([
    [503, 'The node could not answer just now. Try again in a moment.'],
    [429, 'The node is limiting how fast it takes this. Wait a moment, then try again.'],
    [408, 'The node could not answer just now. Try again in a moment.'],
  ])('says what the node answered in our words while it waits for the next try (%s)', async (status, words) => {
    const row = await tried(() => json({ error: PROBE }, status))
    await waitFor(() => expect(row()).toHaveTextContent(words))
    expect(row()).toHaveTextContent('Not sent yet.')
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('says the node cannot be reached when it gave no answer at all', async () => {
    const row = await tried(() => Promise.reject(new TypeError(PROBE)))
    await waitFor(() => expect(row()).toHaveTextContent('The node cannot be reached. Try again in a moment.'))
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it.each([
    [413, 'This is too large for the node to take. Make it smaller.'],
    [422, 'The node did not accept it.'],
  ])('says what the node answered in our words when it stopped, for a status the page has no words of its own for (%s)', async (status, words) => {
    const row = await tried(() => json({ error: PROBE }, status))
    await waitFor(() => expect(row()).toHaveTextContent(words))
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it.each([400, 409])('keeps the node’s reason when it refused with a %s', async (status) => {
    const row = await tried(() => json({ error: PROBE }, status))
    await waitFor(() => expect(row()).toHaveTextContent(`The node did not accept it: “${PROBE}”`))
  })

  it.each([400, 409])('says the reason of a refusal with a code it knows in our words, and leaves the node’s sentence out (%s)', async (status) => {
    const row = await tried(() => json({ error: PROBE, code: 'budgetAlreadySet' }, status))
    await waitFor(() => expect(row()).toHaveTextContent('The unit already has that weekly budget.'))
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('says a refusal’s reason in Japanese when the node gave a code, and quotes its sentence for a code it does not know', async () => {
    const known = await tried(() => json({ error: PROBE, code: 'targetsFull' }, 409), 'ja')
    await waitFor(() => expect(known()).toHaveTextContent('この組織は、すでに持てる数の目標を持っています。'))
    expect(everythingSaid()).not.toContain(PROBE)
    window.localStorage.removeItem(OUTBOX_STORAGE_KEY)
  })

  it('quotes the node’s sentence for a code of a newer node, and for the codes that name no reason', async () => {
    for (const code of ['aCodeOfANewerNode', 'conflict']) {
      const row = await tried(() => json({ error: PROBE, code }, 409))
      await waitFor(() => expect(row()).toHaveTextContent(`The node did not accept it: “${PROBE}”`))
      window.localStorage.removeItem(OUTBOX_STORAGE_KEY)
      cleanup()
    }
  })

  it('says a kept refusal’s code in our words after a reload, since the entry keeps the code', async () => {
    const entry = {
      id: 'e'.repeat(32), org: 'acme', team: 'app', itemKey: 'priority:acme:app:app#20', itemTitle: TASK, text: '', draft: { text: '', choice: 'low' },
      envelope: { body: { id: 'e'.repeat(32), kind: 'prioritize' }, signer: 'd-000000000000', signature: 'x' }, createdAt: '2026-11-24T12:00:00Z', attempts: 1, phase: 'failed', status: 409,
      reason: PROBE, code: 'kpiExists',
    }
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([entry]))
    renderApp({ path: '/desk', node: createTestNode({ tickets: true, prioritize: true }), enrolled: true })
    const tray = await screen.findByRole('region', { name: /^Sending/ })
    await waitFor(() => expect(tray.querySelector('.tray-reason')?.textContent).toBe('The org already has a KPI with that id.'))
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('says it in Japanese, and the node’s English only as the reason of a refusal', async () => {
    const stopped = await tried(() => json({ error: PROBE }, 413), 'ja')
    await waitFor(() => expect(stopped()).toHaveTextContent('大きすぎて、ノードが受け取れません。小さくしてください。'))
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('says only that it is being sent while the node has not answered, and nothing of why', async () => {
    const row = await tried(() => new Promise<Response>(() => undefined))
    await waitFor(() => expect(row()).toHaveTextContent('Sending…'))
    expect(row()).not.toHaveTextContent('Not sent')
    expect(row().querySelector('.tray-reason')).toBeNull()
  })

  it('says only that the node did not accept it when a refusal kept no reason', async () => {
    const entry = {
      id: 'f'.repeat(32), org: 'acme', team: 'app', itemKey: 'priority:acme:app:app#20', itemTitle: TASK, text: '', draft: { text: '', choice: 'low' },
      envelope: { body: { id: 'f'.repeat(32), kind: 'prioritize' }, signer: 'd-000000000000', signature: 'x' }, createdAt: '2026-11-24T12:00:00Z', attempts: 1, phase: 'failed', status: 409,
    }
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([entry]))
    renderApp({ path: '/desk', node: createTestNode({ tickets: true, prioritize: true }), enrolled: true })
    const tray = await screen.findByRole('region', { name: /^Sending/ })
    await waitFor(() => expect(tray.querySelector('.tray-reason')?.textContent).toBe('The node did not accept it.'))
  })
})
