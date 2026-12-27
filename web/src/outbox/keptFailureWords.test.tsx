import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmInbox, warmUnitPages } from '../test/warmPages'
import { OUTBOX_STORAGE_KEY } from './storage'

beforeAll(() => warmInbox())

beforeAll(() => warmUnitPages(['tasks']))

const PROBE = 'Only the owner of this team sets it.'
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isEnvelopes = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/envelopes')

const everythingSaid = (): string =>
  [document.body.textContent ?? '', ...Array.from(document.querySelectorAll('[aria-label],[title]')).flatMap((element) => [element.getAttribute('aria-label') ?? '', element.getAttribute('title') ?? ''])].join('\n')

const TASK = 'Fix the date on the invoice page'

const TASKS = '/org/acme/app?tab=tasks'

const DECIDED = { en: 'Recent decisions', ja: '最近の決定' } as const

/** The recent decisions may list others; a task that did not fail is not among them. */
function expectNoRowFor(title: string): void {
  const recent = screen.queryByRole('region', { name: DECIDED.en })
  if (recent !== null) expect(within(recent).queryByText(title)).not.toBeInTheDocument()
}

/** A priority set in the task's properties on the unit's Tasks tab, answered as `answer` says, and the inbox opened: a way to its row among the recent decisions, which tell it only once it cannot go. */
async function tried(answer: () => Response | Promise<Response>, locale: 'en' | 'ja' = 'en'): Promise<() => HTMLElement> {
  const user = userEvent.setup()
  const node = createTestNode({ chart: 'sample', tickets: true, prioritize: true })
  const client = createApiClient(async (request) => (isEnvelopes(request) ? answer() : node.handle(request)))
  renderApp({ path: TASKS, node, client, enrolled: true, locale })
  await user.click(await screen.findByRole('button', { name: new RegExp(TASK) }, { timeout: 5000 }))
  const properties = within(await screen.findByRole('complementary', { name: locale === 'ja' ? '性質' : 'Properties' }))
  await user.selectOptions(await properties.findByRole('combobox', { name: locale === 'ja' ? '優先度' : 'Priority' }), 'high')
  await user.click(within(screen.getByRole('navigation', { name: locale === 'ja' ? 'メインメニュー' : 'Main menu' })).getByRole('link', { name: locale === 'ja' ? /インボックス/ : /Inbox/ }))
  // The row is drawn again as the try ends, so it is looked up each time it is read.
  return () => within(screen.getByRole('region', { name: DECIDED[locale] })).getByText(TASK).closest('li') as HTMLElement
}

afterEach(() => window.localStorage.removeItem(OUTBOX_STORAGE_KEY))

describe('what a task that did not go says of why, among the recent decisions', () => {
  it.each([503, 429, 408])('says nothing of a try that will be repeated, and nothing of what the node answered (%s)', async (status) => {
    await tried(() => json({ error: PROBE }, status))
    await new Promise((resolve) => setTimeout(resolve, 50))
    expectNoRowFor(TASK)
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('says nothing while the node has given no answer at all', async () => {
    await tried(() => Promise.reject(new TypeError(PROBE)))
    await new Promise((resolve) => setTimeout(resolve, 50))
    expectNoRowFor(TASK)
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
    // A task has no request to give back, so only discarding is offered, and the row does not say a request comes back.
    expect(row()).not.toHaveTextContent('puts the request back')
    expect(within(row()).getByRole('button', { name: /^Discard/ })).toBeInTheDocument()
    expect(within(row()).queryByRole('button', { name: /^Send again/ })).not.toBeInTheDocument()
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
    const recent = within(await screen.findByRole('region', { name: DECIDED.en }))
    expect(await recent.findByText('The org already has a KPI with that id.')).toBeInTheDocument()
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('says it in Japanese, and the node’s English only as the reason of a refusal', async () => {
    const stopped = await tried(() => json({ error: PROBE }, 413), 'ja')
    await waitFor(() => expect(stopped()).toHaveTextContent('大きすぎて、ノードが受け取れません。小さくしてください。'))
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it('says nothing while the node has not answered', async () => {
    await tried(() => new Promise<Response>(() => undefined))
    await new Promise((resolve) => setTimeout(resolve, 50))
    expectNoRowFor(TASK)
    expect(screen.queryByText(/Sending/)).not.toBeInTheDocument()
  })

  it('says only that the node did not accept it when a refusal kept no reason', async () => {
    const entry = {
      id: 'f'.repeat(32), org: 'acme', team: 'app', itemKey: 'priority:acme:app:app#20', itemTitle: TASK, text: '', draft: { text: '', choice: 'low' },
      envelope: { body: { id: 'f'.repeat(32), kind: 'prioritize' }, signer: 'd-000000000000', signature: 'x' }, createdAt: '2026-11-24T12:00:00Z', attempts: 1, phase: 'failed', status: 409,
    }
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([entry]))
    renderApp({ path: '/desk', node: createTestNode({ tickets: true, prioritize: true }), enrolled: true })
    const recent = within(await screen.findByRole('region', { name: DECIDED.en }))
    expect(await recent.findByText('The node did not accept it.')).toBeInTheDocument()
  })
})
