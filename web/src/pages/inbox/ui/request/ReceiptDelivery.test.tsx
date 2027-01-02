import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { DecisionEntry, Envelope, Signed, TeamSnapshot } from '@/api/clientApi'
import { DECISIONS_KEY } from '@/api/queries'
import { loadOutbox, OUTBOX_STORAGE_KEY } from '@/entities/outbox'
import { openDecide } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

it.each([
  ['judge', 'Drop support for the old export format?', 'this device cannot write to agents: its key is not kept as this team takes'],
  ['answer', 'Add a second frontend agent', 'the request does not offer this choice'],
  ['judge', 'Drop support for the old export format?', 'The node stopped.', 'envelopeCutShort', /^It is not known whether this took effect\./],
  ['answer', 'Add a second frontend agent', 'The node stopped.', 'envelopeCutShort', /^It is not known whether this took effect\./],
] as const)('gives the draft back for a refused %s in the node log', async (kind, title, message, code?: string, said?: RegExp) => {
  const node = createTestNode()
  const note = 'Keep this with my answer.'
  let logged: DecisionEntry | undefined
  const client = createApiClient(async (request) => {
    if (logged !== undefined && new URL(request.url).pathname === '/api/decisions') return Response.json({ entries: [logged] })
    if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
    const { envelope: { body } } = await request.json() as { envelope: Signed<Envelope> }
    expect(body.kind).toBe(kind)
    logged = { id: body.id, target: body.target, kind: body.kind, org: 'acme', team: 'app', decidedAt: body.at, text: note, ...(kind === 'answer' ? { choice: 'approve', choiceLabel: 'Approve' } : {}), state: { kind: 'refused', message, ...(code === undefined ? {} : { code }) } }
    return Response.json({ outcome: 'queued' }, { status: 202 })
  })
  const path = kind === 'judge' ? '/desk?item=acme%3Aapp%3Aapp%2314' : PROPOSAL_OPEN
  renderApp({ path, node, client, enrolled: true })
  const user = userEvent.setup()
  const box = await openDecide(title)
  if (kind === 'answer') await user.click(box.getByRole('checkbox', { name: /Approve/ }))
  await user.type(box.getByRole('textbox'), note)
  await user.click(box.getByRole('button', { name: /^Decide/ }))
  const again = await screen.findByRole('button', { name: 'Decide again' })
  const card = within(again.closest('article')!)
  expect(card.getByRole('button', { name: 'Next request' })).toBeVisible()
  if (said !== undefined) expect(card.getByText(said)).toBeVisible()
  expect(card.getByText(said === undefined ? 'The decision was not accepted' : 'Not known if it took effect')).toBeVisible()
  await user.click(again)
  expect((await openDecide(title)).getByRole('textbox')).toHaveValue(note)
})

it('returns a logged judgment to the request that answers its work item', async () => {
  const id = 'a'.repeat(32)
  const title = 'Drop support for the old export format?'
  const text = 'Keep the export while external users need it.'
  const node = createTestNode()
  const client = createApiClient((request) => {
    if (new URL(request.url).pathname === `/api/decisions/${id}`) {
      const entry: DecisionEntry = { id, org: 'acme', team: 'app', kind: 'judge', target: 'app#14', title, text, decidedAt: new Date().toISOString(), state: { kind: 'refused', message: 'this device cannot write to agents: its key is not kept as this team takes' } }
      return Promise.resolve(Response.json(entry))
    }
    return node.handle(request)
  })
  renderApp({ path: `/desk?item=decided%3A${id}`, node, client, enrolled: true })
  const again = await screen.findByRole('button', { name: 'Decide again' })
  act(() => {
    fireEvent.click(again)
    fireEvent.click(again)
  })
  await userEvent.click(await screen.findByRole('option', { name: /Drop support for the old export format/ }))
  expect((await openDecide(title)).getByRole('textbox')).toHaveValue(text)
})

it('reopens the request when another tab gives up its refused answer', async () => {
  const node = createTestNode()
  const client = createApiClient(async (request) => {
    if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
    const { envelope: { body } } = await request.json() as { envelope: Signed<Envelope> }
    return Response.json({ error: `the team's node refused: no request ${body.target} waits for a decision from ${body.account}` }, { status: 409 })
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  const user = userEvent.setup()
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Keep while reading.')
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  await screen.findByText('The decision was not accepted')
  act(() => {
    const oldValue = window.localStorage.getItem(OUTBOX_STORAGE_KEY)
    window.localStorage.removeItem(OUTBOX_STORAGE_KEY)
    window.dispatchEvent(new StorageEvent('storage', { key: OUTBOX_STORAGE_KEY, oldValue, storageArea: window.localStorage }))
  })
  expect(screen.queryByText('Decided on “Approve”')).not.toBeInTheDocument()
  expect((await openDecide()).getByRole('textbox', { name: /^Comment/ })).toHaveValue('Keep while reading.')
})

it.each(['refused', 'applied'] as const)('shows the matching %s log alongside the state of the kept answer', async (status) => {
  const node = createTestNode()
  const user = userEvent.setup()
  let posts = 0
  let logged: DecisionEntry | undefined
  const client = createApiClient((request) => {
    if (logged !== undefined && request.method === 'GET' && new URL(request.url).pathname === '/api/decisions') {
      return Promise.resolve(Response.json({ entries: [logged] }))
    }
    if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
    posts += 1
    return Promise.resolve(Response.json({ error: 'The home node refused the answer.' }, { status: 409 }))
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  await screen.findByRole('button', { name: 'Decide again' })
  const kept = loadOutbox()[0]
  if (kept?.kind !== 'answer') throw new Error('A signed answer must be kept')
  const { id, target, at, kind } = kept.envelope.body
  logged = {
    id, target, kind, org: kept.org, team: kept.team, text: '', decidedAt: at, choice: 'approve',
    choiceLabel: 'Approve', state: status === 'refused' ? { kind: status, message: 'The team declined this answer.' } : { kind: status },
  }
  await refreshQueries(DECISIONS_KEY)
  const article = within(screen.getByRole('article', { name: 'Add a second frontend agent' }))
  if (status === 'refused') {
    expect(await article.findByText(/The home node refused the answer\..*The team declined this answer\./)).toBeVisible()
    expect(article.queryByRole('button', { name: 'Retry' })).not.toBeInTheDocument()
    await user.click(article.getByRole('button', { name: 'Decide again' }))
    expect(loadOutbox()).toEqual([])
    expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
  } else {
    expect(await article.findByText('Decided on “Approve”')).toBeVisible()
    expect(article.queryByRole('button', { name: 'Decide again' })).not.toBeInTheDocument()
  }
  expect(posts).toBe(1)
})

it.each([
  ['the answer and the log', 'envelopeCutShort', 'envelopeCutShort'],
  ['the log alone', undefined, 'envelopeCutShort'],
  ['the answer alone', 'envelopeCutShort', undefined],
] as const)('does not say that a decision was not accepted when nobody can know, by %s', async (_from, answered, recorded) => {
  const node = createTestNode()
  const user = userEvent.setup()
  let logged: DecisionEntry | undefined
  const client = createApiClient((request) => {
    if (logged !== undefined && request.method === 'GET' && new URL(request.url).pathname === '/api/decisions') return Promise.resolve(Response.json({ entries: [logged] }))
    if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
    return Promise.resolve(Response.json({ error: 'The home node refused the answer.', code: answered }, { status: 409 }))
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  await screen.findByRole('button', { name: 'Decide again' })
  const kept = loadOutbox()[0]
  if (kept?.kind !== 'answer') throw new Error('A signed answer must be kept')
  const { id, target, at, kind } = kept.envelope.body
  const state = { kind: 'refused', message: 'The team declined this answer.', ...(recorded === undefined ? {} : { code: recorded }) } as const
  logged = { id, target, kind, org: kept.org, team: kept.team, text: '', decidedAt: at, choice: 'approve', choiceLabel: 'Approve', state }
  await refreshQueries(DECISIONS_KEY)
  const article = within(screen.getByRole('article', { name: 'Add a second frontend agent' }))
  expect(await article.findByText('Not known if it took effect')).toBeVisible()
  expect(article.getByText('It is not known whether this took effect. Check how it stands now before you decide again.')).toBeVisible()
  expect(article.queryByText(/did not accept|declined|refused/)).not.toBeInTheDocument()
  expect(article.getByRole('button', { name: 'Decide again' })).toBeVisible()
})

it('retries the same signed answer and gives it up before reopening the decision after a refusal', async () => {
  const node = createTestNode()
  const posts: unknown[] = []
  let refuse: () => void = () => undefined
  const refusal = new Promise<Response>((resolve) => {
    refuse = () => resolve(Response.json({ error: 'That request is no longer open.' }, { status: 409 }))
  })
  const client = createApiClient(async (request) => {
    if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
    posts.push(await request.clone().json())
    return posts.length === 1 ? Response.json({ error: 'Try again soon.' }, { status: 503, headers: { 'Retry-After': '120' } }) : refusal
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  const user = userEvent.setup()
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Go ahead.')
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))

  const retry = await screen.findByRole('button', { name: 'Retry' })
  const receipt = within(retry.closest('article')!)
  expect(receipt.getByText(/Not sent yet. Next try/)).toBeVisible()
  expect(receipt.queryByRole('button', { name: 'Next request' })).not.toBeInTheDocument()
  await user.click(retry)
  await waitFor(() => expect(posts).toHaveLength(2))
  expect(posts[1]).toEqual(posts[0])
  expect(receipt.queryByText(/Decided on/)).not.toBeInTheDocument()
  expect(receipt.getByText('Not sent yet. Trying again now.')).toBeVisible()

  refuse()
  const problem = within(await receipt.findByRole('alert'))
  expect(problem.getByText('The decision could not be sent')).toBeVisible()
  expect(problem.getByText('Choice: “Approve”')).toBeVisible()
  expect(problem.getByText(/That request is no longer open/)).toBeVisible()
  expect(problem.queryByRole('button', { name: 'Retry' })).not.toBeInTheDocument()
  await user.click(problem.getByRole('button', { name: 'Decide again' }))
  await waitFor(() => expect(loadOutbox()).toEqual([]))
  expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
  expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Go ahead.')
  expect(posts).toHaveLength(2)
  expect(node.decisions()).toHaveLength(0)
})

it.each(['response', 'log'] as const)('gives back only the choice when the team reports its refusal in the %s', async (from) => {
  const node = createTestNode()
  const user = userEvent.setup()
  let posts = 0
  let logged: DecisionEntry | undefined
  const message = 'this device cannot write to agents: its key is not kept as this team takes'
  const client = createApiClient(async (request) => {
    if (logged !== undefined && new URL(request.url).pathname === '/api/decisions') return Response.json({ entries: [logged] })
    if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
    posts += 1
    if (from === 'response') return Response.json({ error: `the team's node refused: ${message}` }, { status: 409 })
    const { envelope: { body } } = await request.json() as { envelope: Signed<Envelope> }
    if (body.kind !== 'answer') throw new Error('Expected an answer')
    logged = { id: body.id, target: body.target, kind: body.kind, org: 'acme', team: 'app', decidedAt: body.at, text: body.payload.text, choice: 'approve', choiceLabel: 'Approve', state: { kind: 'refused', message } }
    return Response.json({ outcome: 'queued' }, { status: 202 })
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Keep this with the approval.')
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  const chooseOnly = await screen.findByRole('button', { name: 'Keep only the choice' })
  expect(within(chooseOnly.closest('article')!).getByText('Send words to App from a registered app')).toBeVisible()
  expect(within(chooseOnly.closest('article')!).getByText(/key kept as this browser/)).toBeVisible()
  await user.click(chooseOnly)
  await waitFor(() => expect(loadOutbox()).toEqual([]))
  expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
  expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('')
  expect(posts).toBe(1)
  expect(node.decisions()).toHaveLength(0)
})

it.each([
  ['present', 'response'], ['present', 'log'], ['gone', 'response'], ['gone', 'log'], ['unreadable', 'response'], ['unreadable', 'log'],
] as const)('reads the %s request again when the refusal arrives in the %s', async (result, from) => {
  const node = createTestNode()
  const user = userEvent.setup()
  let posts = 0
  let reads = 0
  let inspect = false
  let log: DecisionEntry | undefined
  const id = 'r-20261124-113000-c3d4'
  const client = createApiClient(async (request) => {
    if (request.method === 'POST' && request.url.endsWith('/envelopes')) {
      posts += 1
      const { envelope: { body } } = await request.json() as { envelope: Signed<Envelope> }
      if (body.kind !== 'answer') throw new Error('Expected an answer')
      const message = `no request ${body.target} waits for a decision from ${body.account}`
      if (from === 'response') return Response.json({ error: `the team's node refused: ${message}` }, { status: 409 })
      log = { id: body.id, target: body.target, kind: body.kind, org: 'acme', team: 'app', decidedAt: body.at, text: body.payload.text, choice: 'approve', state: { kind: 'refused', message } }
      return Response.json({ outcome: 'queued' }, { status: 202 })
    }
    const path = new URL(request.url).pathname
    if (log !== undefined && path === '/api/decisions') return Response.json({ entries: [log] })
    if (!inspect || !path.endsWith('/teams/app/view')) return node.handle(request)
    reads += 1
    if (result === 'unreadable') return Response.json({ error: 'The team is unavailable.' }, { status: 503 })
    const answer = await (await node.handle(request)).json() as TeamSnapshot
    const requests = answer.view.requests.flatMap((item) => item.id !== id ? [item] : result === 'gone' ? [] : [{ ...item, title: 'The current request' }])
    return Response.json({ ...answer, view: { ...answer.view, requests }, mine: result === 'gone' ? answer.mine.filter((key) => key !== id) : answer.mine })
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Please keep this note.')
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  const see = await screen.findByRole('button', { name: 'See the current request' })
  inspect = true
  await user.click(see)

  if (result === 'unreadable') {
    expect(await screen.findByText('The team’s requests could not be read. The answer is still kept.')).toBeVisible()
    expect(screen.getByRole('button', { name: 'See the current request' })).toBeEnabled()
    if (from === 'response') expect(loadOutbox()).toHaveLength(1)
    expect(within(see.closest('article')!).getByText('Please keep this note.')).toBeVisible()
  } else {
    if (result === 'gone') {
      await waitFor(() => expect(screen.getByText('This request is not in the inbox')).toBeVisible())
      expect(screen.getByRole('button', { name: 'Back to the Inbox' })).toBeVisible()
    }
    else {
      expect(await screen.findByRole('heading', { name: 'The current request' })).toBeVisible()
      expect((await openDecide()).getByRole('textbox', { name: /^Comment/ })).toHaveValue('Please keep this note.')
    }
    expect(loadOutbox()).toEqual([])
  }
  expect(reads).toBe(1)
  expect(posts).toBe(1)
})

it('reopens the request beside its kept answer when sending still needs sign-in after a reload', async () => {
  const node = createTestNode()
  const user = userEvent.setup()
  const client = createApiClient((request) => request.method === 'POST' && request.url.endsWith('/envelopes')
    ? Promise.resolve(Response.json({ error: 'sign in again: this sign-in was made with a key the provider does not publish' }, { status: 401 }))
    : node.handle(request))
  const { unmount } = renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Keep this answer.')
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  await screen.findByRole('button', { name: 'Sign in' })
  unmount()

  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  const request = await screen.findByRole('article', { name: 'Add a second frontend agent' })
  expect(within(request).getByText('Keep this answer.')).toBeVisible()
  expect(screen.queryByText('This request is not in the inbox')).not.toBeInTheDocument()
  expect(loadOutbox()).toHaveLength(1)
  expect(node.decisions()).toHaveLength(0)
})
