import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView } from '@/api/teamview'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { viaMarkOf } from './via'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

/** The sample view, with `via` as the node gives it on the requests named: the others have none. */
const viewWith = (via: Record<string, string>) => ({
  ...sampleTeamView,
  requests: sampleTeamView.requests.map((request) => (via[request.title] === undefined ? request : { ...request, via: via[request.title] })),
})
const card = (title: string) => screen.getByRole('option', { name: new RegExp(title.replace('?', '\\?')) })
const openRequest = () => screen.getByRole('article')

describe('the mark of a request by how it reached the node', () => {
  it('is the agent key’s for agent-key and for a value this screen does not know, the revoked key’s for revoked-agent-key, and none with no via (#1853)', () => {
    expect(viaMarkOf({ via: 'agent-key' })).toBe('agentKey')
    expect(viaMarkOf({ via: 'revoked-agent-key' })).toBe('revokedAgentKey')
    expect(viaMarkOf({ via: 'agent-key-of-a-later-release' })).toBe('agentKey')
    expect(viaMarkOf({})).toBeUndefined()
  })
})

describe('a request raised with an agent key, in the inbox (#1853)', () => {
  it('is marked in its row and on its own screen, with what the mark means; a revoked key reads differently; a request with no via has no mark', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view: viewWith({ [PROPOSAL]: 'agent-key', [QUESTION]: 'revoked-agent-key' }) }) })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    const plain = within(card(PROPOSAL)).getByText('Agent key')
    expect(plain).toHaveAttribute('title', 'Raised by an agent with its own key, from another machine than the node.')
    const revoked = within(card(QUESTION)).getByText('Agent key (revoked)')
    expect(revoked).toHaveAttribute('title', 'Raised with an agent key that has been revoked since. The request is still open.')
    expect(revoked.textContent).not.toBe(plain.textContent)
    // A key beside the words, never alone, and a struck key for a revoked one: another shape, not another colour.
    expect(plain.querySelector('use')?.getAttribute('href')).toBe('#i-key')
    expect(revoked.querySelector('use')?.getAttribute('href')).toBe('#i-key-revoked')
    expect(within(card(PENDING)).queryByText(/Agent key/)).not.toBeInTheDocument()

    expect(within(openRequest()).getByText('Agent key')).toBeInTheDocument()
    expect(within(openRequest()).getByText('Raised by an agent with its own key, from another machine than the node.').closest('[data-slot="info-content"]')).toBeNull()

    await user.click(card(QUESTION))
    await screen.findByRole('heading', { level: 2, name: QUESTION })
    expect(within(openRequest()).getByText('Agent key (revoked)')).toBeInTheDocument()
    expect(within(openRequest()).getByText('Raised with an agent key that has been revoked since. The request is still open.').closest('[data-slot="info-content"]')).toBeNull()

    await user.click(card(PENDING))
    await screen.findByRole('heading', { level: 2, name: PENDING })
    expect(within(openRequest()).queryByText(/Agent key/)).not.toBeInTheDocument()
    expect(within(openRequest()).queryByText(/Raised/)).not.toBeInTheDocument()
  })

  it('marks a value this screen does not know as an agent key, in the row and on the screen', async () => {
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode({ view: viewWith({ [PROPOSAL]: 'agent-key-of-a-later-release' }) }) })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(within(card(PROPOSAL)).getByText('Agent key')).toBeInTheDocument()
    expect(within(openRequest()).getByText('Raised by an agent with its own key, from another machine than the node.').closest('[data-slot="info-content"]')).toBeNull()
    expect(screen.queryByText(/revoked/)).not.toBeInTheDocument()
  })

  it('says both marks and what they mean in Japanese', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, locale: 'ja', node: createTestNode({ view: viewWith({ [PROPOSAL]: 'agent-key', [QUESTION]: 'revoked-agent-key' }) }) })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(within(card(PROPOSAL)).getByText('エージェントの鍵')).toHaveAttribute('title', 'エージェントが自分の鍵で、ノードとは別のマシンから起案したリクエストです。')
    expect(within(card(QUESTION)).getByText('エージェントの鍵（取り消し済み）')).toHaveAttribute('title', 'あとから取り消されたエージェントの鍵で起案したリクエストです。まだ答えていません。')
    expect(within(openRequest()).getByText('エージェントが自分の鍵で、ノードとは別のマシンから起案したリクエストです。')).toBeInTheDocument()
    await user.click(card(QUESTION))
    await screen.findByRole('heading', { level: 2, name: QUESTION })
    expect(within(openRequest()).getByText('あとから取り消されたエージェントの鍵で起案したリクエストです。まだ答えていません。')).toBeInTheDocument()
  })
})
