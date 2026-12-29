import { screen, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { convergenceQuery } from '@/api/lazyQueries/convergence'
import { POLL_MS } from '@/api/queries'
import { convergenceAt } from '@/mock/features/convergence'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const PATH = '/api/orgs/acme/convergence'
const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
const region = (name = 'Versions of the org’s definition') => screen.findByRole('region', { name })
const rowOf = (label: string): HTMLElement => screen.getByText(label).closest('li') as HTMLElement

type Options = Parameters<typeof createTestNode>[0]

/** The org screen against a mock node with the options, whose convergence route answers `answer` when one is given; the paths it was asked for are kept. */
function open({ options = { chart: 'sample', convergence: true }, answer, locale }: { options?: Options; answer?: () => Promise<Response>; locale?: 'en' | 'ja' } = {}) {
  const node = createTestNode(options)
  const asked = new Set<string>()
  const client = createApiClient(async (request) => {
    asked.add(pathOf(request))
    return answer !== undefined && pathOf(request) === PATH ? answer() : node.handle(request)
  })
  renderApp({ path: '/org/acme', node, client, enrolled: true, ...(locale === undefined ? {} : { locale }) })
  return asked
}

// It comes after the page: its import counts in no wait of a test.
beforeAll(async () => void (await import('./OrgConvergence')))

describe('the versions of the org’s definition under the org’s tree', () => {
  it('draws the newest and each node in the node’s order: this node up to date, the late one in red, and why the others are not known', async () => {
    open()
    const shown = await region()
    await within(shown).findByText(/^The newest is version 5, held since /)
    const rows = within(shown).getAllByRole('listitem').filter((item) => item.classList.contains('cv-node'))
    expect(rows.map((row) => row.querySelector('b')?.textContent)).toEqual(['Alice’s node', 'Carol’s node', 'Dave’s node', 'Erin’s node'])
    expect(within(rowOf('Alice’s node')).getByText('(this node)')).toBeInTheDocument()
    expect(within(rowOf('Carol’s node')).queryByText('(this node)')).not.toBeInTheDocument()
    expect(within(rowOf('Alice’s node')).getByText(/^Version 5, the newest/)).toBeInTheDocument()
    expect(within(rowOf('Carol’s node')).getByText(/^Version 4 of 5/)).toBeInTheDocument()
    expect(within(rowOf('Dave’s node')).getByText('This node could not get an answer from it.')).toBeInTheDocument()
    expect(within(rowOf('Erin’s node')).getByText(/^It runs release 0\.15\.0, which does not say which version it holds/)).toBeInTheDocument()
  })

  it('draws only the node the node says is late in red, with the words that say so', async () => {
    open()
    await within(await region()).findByText('Carol’s node')
    expect(rowOf('Carol’s node')).toHaveClass('is-late')
    expect(within(rowOf('Carol’s node')).getByText('Behind for more than 10 minutes')).toBeInTheDocument()
    for (const label of ['Alice’s node', 'Dave’s node', 'Erin’s node']) {
      expect(rowOf(label)).not.toHaveClass('is-late')
      expect(within(rowOf(label)).queryByText('Behind for more than 10 minutes')).not.toBeInTheDocument()
    }
  })

  it('says each team’s state, and no number for a team that has not said which version it applied', async () => {
    open()
    await within(await region()).findByText('Carol’s node')
    const stateOf = (team: string) => screen.getByText(team).closest('li')?.textContent
    expect(stateOf('app')).toBe('app Running, with version 5 applied')
    expect(stateOf('lab')).toBe('lab Placed on this node, which is not set up to run it')
    expect(stateOf('site')).toBe('site Running; it has not said which version it applied')
    expect(stateOf('shop')).toBe('shop Not running: it does not start or does not answer')
  })

  it('takes a late node from the node’s word alone: an older version the node does not call late is not red', async () => {
    const answer = convergenceAt('acme', new Date())
    const nodes = answer.nodes.map((one) => (one.state === 'read' ? { ...one, isLate: false } : one))
    open({ answer: async () => Response.json({ ...answer, nodes }) })
    await within(await region()).findByText(/^Version 4 of 5/)
    expect(rowOf('Carol’s node')).not.toHaveClass('is-late')
    expect(screen.queryByText('Behind for more than 10 minutes')).not.toBeInTheDocument()
  })

  it('draws the node’s sentence for a reason code it does not know, and its own words, not the node’s, for one it knows', async () => {
    const answer = convergenceAt('acme', new Date())
    const unreachable = { node: { origin: 'https://f.example', label: 'Frank’s node' }, isHome: false, state: 'unreachable', reason: 'It timed out.', code: 'timedOut' }
    open({ answer: async () => Response.json({ ...answer, nodes: [...answer.nodes, unreachable] }) })
    await within(await region()).findByText('Frank’s node')
    expect(within(rowOf('Frank’s node')).getByText('It timed out.')).toBeInTheDocument()
    expect(screen.queryByText('This node could not get an answer from the node.')).not.toBeInTheDocument()
  })

  it('leaves out the newest’s time and a team whose state it does not know when the node gives none', async () => {
    const answer = convergenceAt('acme', new Date())
    const nodes = answer.nodes.map((one) => (one.isHome && one.state === 'read' ? { ...one, teams: [...one.teams, { team: 'later', state: 'paused' }] } : one))
    open({ answer: async () => Response.json({ ...answer, newest: { version: 5 }, nodes }) })
    expect(await within(await region()).findByText('The newest is version 5.')).toBeInTheDocument()
    expect(screen.getByText('app')).toBeInTheDocument()
    expect(screen.queryByText('later')).not.toBeInTheDocument()
  })

  it('shows a loading state, and no version, until the node answers', async () => {
    open({ answer: () => new Promise<Response>(() => undefined) })
    const shown = await region()
    expect(await within(shown).findByText('Asking the org’s nodes which version they hold.')).toBeInTheDocument()
    expect(within(shown).getByRole('status')).toHaveAttribute('aria-busy', 'true')
    expect(within(shown).queryByText(/version \d/i)).not.toBeInTheDocument()
  })

  it('says a failed read in its place and leaves the tree as it is', async () => {
    open({ answer: async () => new Response(JSON.stringify({ error: 'down' }), { status: 500, headers: { 'content-type': 'application/json' } }) })
    expect(await within(await region()).findByRole('alert')).toHaveTextContent(/^Could not load the versions of the org’s definition/)
    expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
  })

  it('is read again while the screen is open, so that a version arriving is seen without a reload', () => {
    expect(convergenceQuery(createApiClient(async () => new Response()), 'acme').refetchInterval).toBe(POLL_MS)
  })

  it('says the same in Japanese, with the glossary’s words', async () => {
    open({ locale: 'ja' })
    const shown = await region('組織の構成と権限の反映状況')
    await within(shown).findByText(/^最新は版 5 です（/)
    expect(within(rowOf('Alice’s node')).getByText('(このノード)')).toBeInTheDocument()
    expect(within(rowOf('Carol’s node')).getByText(/^版 4（最新は版 5）/)).toBeInTheDocument()
    expect(within(rowOf('Carol’s node')).getByText('10 分以上遅れています')).toBeInTheDocument()
    expect(within(rowOf('Dave’s node')).getByText('このノードは、そのノードから答えを得られませんでした。')).toBeInTheDocument()
  })
})

describe('who is shown the versions of the org’s definition', () => {
  it('is not a hosted member, who is sent to the desk: the node is not asked', async () => {
    const asked = open({ options: { chart: 'sample', convergence: true, guest: { member: 'dave', label: 'Dave' } } })
    await screen.findByRole('heading', { level: 1 })
    expect(screen.queryByRole('region', { name: 'Versions of the org’s definition' })).not.toBeInTheDocument()
    expect(asked.has(PATH)).toBe(false)
  })

  it('is not asked of a node that does not list the capability', async () => {
    const asked = open({ options: { chart: 'sample' } })
    await screen.findByRole('group', { name: 'Tree of units' })
    expect(screen.queryByRole('region', { name: 'Versions of the org’s definition' })).not.toBeInTheDocument()
    expect(asked.has(PATH)).toBe(false)
  })
})
