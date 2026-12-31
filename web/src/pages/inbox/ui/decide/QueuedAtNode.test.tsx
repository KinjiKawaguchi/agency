/** A decision made on another device, or before a reload: this browser keeps nothing of it, and only the node's log says it is queued. */
import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient, type ApiClient } from '@/api/client'
import { pile } from '@/test/pile'
import { currentQueryClient, refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

type Node = ReturnType<typeof createTestNode>
type Open = { org: string; team: string; id: string; kind: string; title: string; answerWith: { kind: string; target: string }; options: { key: string }[] }
type Held = Pick<Open, 'org' | 'team' | 'answerWith'> & { choice?: string }

/** The decision the owner made on `request`: with its first option when an answer picks one, in words alone otherwise (a judgement, or a request with no options). */
const decisionOn = (request: Open): Held => ({ ...request, ...(request.answerWith.kind === 'answer' && request.options[0] !== undefined ? { choice: request.options[0].key } : {}) })

const get = (node: Node, path: string): Promise<Response> => node.handle(new Request(`http://mock.local${path}`))
const read = async <T,>(node: Node, path: string): Promise<T> => (await (await get(node, path)).json()) as T

/** Every request that waits for the viewer, in every team the node shows them and can read. */
async function waiting(node: Node): Promise<Open[]> {
  type Me = { orgs: { id: string; teams: { id: string }[] }[] }
  type Snapshot = { view: { requests: Omit<Open, 'org' | 'team'>[] }; mine: string[] }
  const me = await read<Me>(node, '/api/me')
  const teams = me.orgs.flatMap((org) => org.teams.map((team) => ({ org: org.id, team: team.id })))
  const found = await Promise.all(
    teams.map(async ({ org, team }) => {
      const reply = await get(node, `/api/orgs/${org}/teams/${team}/view`)
      if (!reply.ok) return []
      const { view, mine } = (await reply.json()) as Snapshot
      return view.requests.filter((request) => mine.includes(request.id)).map((request) => ({ ...request, org, team }))
    }),
  )
  return found.flat()
}

/** A log that holds a queued entry of the given kind, target and choice for each. */
function queuedLog(...held: Held[]): Response {
  const state = { kind: 'queued', attempts: 1, nextAt: '2026-11-24T12:05:00Z' }
  const entries = held.map(({ org, team, answerWith, choice }, index) => ({ id: `e-${index}`, org, team, ...answerWith, ...(choice === undefined ? {} : { choice }), text: 'go', decidedAt: '2026-11-24T12:00:00Z', state }))
  return Response.json({ entries })
}

/** A client of the node with such a log. */
const clientHolding = (node: Node, ...held: Held[]): ApiClient =>
  createApiClient(async (asked) => (new URL(asked.url, 'http://mock.local').pathname === '/api/decisions' && asked.method === 'GET' ? queuedLog(...held) : node.handle(asked)))

describe('a request whose decision the node holds as queued', () => {
  afterEach(() => window.localStorage.clear())

  it.each(['question', 'proposal', 'pendingDecision'])('is not offered again: a %s', async (kind) => {
    const node = createTestNode({ moreOrgs: true })
    const open = await waiting(node)
    // A judgement's target is the item it judges, which a runtime need not make the request's id (protocol.md): one where the two differ is taken.
    const held = open.find((request) => request.kind === kind && (kind !== 'pendingDecision' || request.id !== request.answerWith.target))
    const other = open.find((request) => request.title !== held?.title)
    if (held === undefined || other === undefined) throw new Error(`The sample node has no ${kind} beside another request.`)
    renderApp({ path: '/desk', node, client: clientHolding(node, decisionOn(held)), enrolled: true })
    expect(await pile.findByText(other.title)).toBeInTheDocument()
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    await waitFor(() => expect(pile.queryByText(held.title)).not.toBeInTheDocument())
  })

  it('is still offered when the decision queued for its target is of another kind', async () => {
    const node = createTestNode({ moreOrgs: true })
    const open = await waiting(node)
    const judged = open.find((request) => request.kind === 'pendingDecision' && request.id !== request.answerWith.target)
    const answered = open.find((request) => request.kind === 'question')
    if (judged === undefined || answered === undefined) throw new Error('The sample node has no judgement beside a question.')
    renderApp({ path: '/desk', node, client: clientHolding(node, { ...judged, answerWith: { kind: 'answer', target: judged.answerWith.target }, choice: 'accept' }, decisionOn(answered)), enrolled: true })
    expect(await pile.findByText(judged.title)).toBeInTheDocument()
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    // The question leaving the pile says the log has been read.
    await waitFor(() => expect(pile.queryByText(answered.title)).not.toBeInTheDocument())
    expect(pile.queryByText(judged.title)).toBeInTheDocument()
  })

  it('is still offered when what is queued is a comment, words with no option picked on a request with options', async () => {
    const node = createTestNode({ moreOrgs: true })
    const open = await waiting(node)
    const commented = open.find((request) => request.answerWith.kind === 'answer' && request.options.length > 0)
    const judged = open.find((request) => request.answerWith.kind === 'judge')
    if (commented === undefined || judged === undefined) throw new Error('The sample node has no request with options beside a judgement.')
    const { org, team, answerWith } = commented
    renderApp({ path: '/desk', node, client: clientHolding(node, { org, team, answerWith }, decisionOn(judged)), enrolled: true })
    expect(await pile.findByText(commented.title)).toBeInTheDocument()
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    // A judgement in words decides, and its request leaving the pile says the log has been read.
    await waitFor(() => expect(pile.queryByText(judged.title)).not.toBeInTheDocument())
    expect(pile.queryByText(commented.title)).toBeInTheDocument()
  })

  it('is in talk while a comment on it is queued, and where the first reading after that puts it: a reading from before does not bring it back', async () => {
    const node = createTestNode({ requestHolds: true })
    const commented = (await waiting(node)).find((request) => request.answerWith.kind === 'answer' && request.options.length > 0)
    if (commented === undefined) throw new Error('The sample node has no request with options.')
    const { org, team, answerWith } = commented
    let isQueued = true
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => (release = resolve))
    let gate = Promise.resolve()
    const client = createApiClient(async (asked) => {
      const { pathname } = new URL(asked.url, 'http://mock.local')
      if (pathname.endsWith('/view')) await gate
      return isQueued && pathname === '/api/decisions' && asked.method === 'GET' ? queuedLog({ org, team, answerWith }) : node.handle(asked)
    })
    const isInTalk = () => screen.queryByRole('button', { name: /^In talk/ }) !== null
    renderApp({ path: '/desk', node, client, enrolled: true })
    await waitFor(() => expect(isInTalk()).toBe(true))
    expect(within(screen.getByRole('listbox', { name: 'Inbox' })).queryByText(commented.title)).not.toBeInTheDocument()
    // The team's node refused it: the entry leaves the queue, and the team is read again.
    gate = held
    isQueued = false
    await refreshQueries(['decisions'])
    await waitFor(() => expect(currentQueryClient().isFetching({ queryKey: ['team'] })).toBeGreaterThan(0))
    expect(isInTalk()).toBe(true)
    release()
    await waitFor(() => expect(isInTalk()).toBe(false))
    expect(within(screen.getByRole('listbox', { name: 'Inbox' })).getByText(commented.title)).toBeInTheDocument()
  })
})
