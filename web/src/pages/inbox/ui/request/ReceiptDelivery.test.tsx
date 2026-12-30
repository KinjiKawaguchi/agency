import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { DecisionEntry, TeamSnapshot } from '@/api/clientApi'
import { DECISIONS_KEY } from '@/api/queries'
import { loadOutbox } from '@/outbox/storage'
import { openDecide } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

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

it('gives back only the choice when the team refuses the browser’s custody for words', async () => {
  const node = createTestNode()
  const user = userEvent.setup()
  let posts = 0
  const client = createApiClient((request) => {
    if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
    posts += 1
    return Promise.resolve(Response.json({ error: 'this device cannot write to agents: its key is not kept as this team takes' }, { status: 403 }))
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

it.each(['present', 'gone', 'unreadable'] as const)('reads the team before giving up an answer when the request is %s', async (result) => {
  const node = createTestNode()
  const user = userEvent.setup()
  let posts = 0
  let reads = 0
  let inspect = false
  const id = 'r-20261124-113000-c3d4'
  const client = createApiClient(async (request) => {
    if (request.method === 'POST' && request.url.endsWith('/envelopes')) {
      posts += 1
      const { envelope } = await request.json() as { envelope: { body: { target: string; account: string } } }
      const { target, account } = envelope.body
      return Response.json({ error: `no request ${target} waits for a decision from ${account}` }, { status: 403 })
    }
    if (!inspect || !new URL(request.url).pathname.endsWith('/teams/app/view')) return node.handle(request)
    reads += 1
    if (result === 'unreadable') return Response.json({ error: 'The team is unavailable.' }, { status: 503 })
    const answer = await (await node.handle(request)).json() as TeamSnapshot
    const requests = answer.view.requests.flatMap((item) => item.id !== id ? [item] : result === 'gone' ? [] : [{ ...item, title: 'The current request' }])
    return Response.json({ ...answer, view: { ...answer.view, requests }, mine: result === 'gone' ? answer.mine.filter((key) => key !== id) : answer.mine })
  })
  renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
  const see = await screen.findByRole('button', { name: 'See the current request' })
  inspect = true
  await user.click(see)

  if (result === 'unreadable') {
    expect(await screen.findByText('The team’s requests could not be read. The answer is still kept.')).toBeVisible()
    expect(screen.getByRole('button', { name: 'See the current request' })).toBeEnabled()
    expect(loadOutbox()).toHaveLength(1)
  } else {
    if (result === 'gone') {
      await waitFor(() => expect(screen.getByText('This request is not in the inbox')).toBeVisible())
      expect(screen.getByRole('button', { name: 'Back to the Inbox' })).toBeVisible()
    }
    else expect(await screen.findByRole('heading', { name: 'The current request' })).toBeVisible()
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
