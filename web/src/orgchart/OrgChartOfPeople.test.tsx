import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, type ApiClient } from '../api/client'
import { createMockNode } from '../mock/node'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const chartNode = () => createTestNode({ chart: 'sample' })

/** The area of a unit, named by its label. */
const area = (label: string): Promise<HTMLElement> => screen.findByRole('region', { name: label })

/** The header of an area: its own, not the headers of the areas in it. */
const header = (of: HTMLElement): HTMLElement => of.querySelector(':scope > .pc-head') as HTMLElement

/** The client over a node, answering the chart's route as the test says, and listing what it was asked. */
function clientOver(node: ReturnType<typeof createMockNode>, chart?: Response): { client: ApiClient; asked: string[] } {
  const asked: string[] = []
  const client = createApiClient((request) => {
    asked.push(`${request.method} ${new URL(request.url, 'http://mock.local').pathname}`)
    return new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/chart' && chart !== undefined ? Promise.resolve(chart.clone()) : node.handle(request)
  })
  return { client, asked }
}

beforeEach(() => window.localStorage.clear())

describe('the org chart of people and agents', () => {
  it('draws the units as areas that nest, each with its head, what it holds and what waits in it', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    const product = await area('Product')
    expect(within(header(product)).getByText('Department head: Alice')).toBeInTheDocument()
    expect(within(header(product)).getByText('3 people, 2 agents')).toBeInTheDocument()
    const dev = within(product).getByRole('region', { name: 'Development' })
    expect(within(header(dev)).getByText('Department head: Development lead')).toBeInTheDocument()
    expect(within(header(dev)).getByText('7 requests waiting')).toBeInTheDocument()
    // The head is named by where it is drawn: a department's head, a team's lead.
    expect(within(header(within(dev).getByRole('region', { name: 'Web' }))).getByText('Team lead: Development lead')).toBeInTheDocument()
    // A unit is inside the unit it names as its parent, and a team inside a team.
    expect(within(within(dev).getByRole('region', { name: 'App' })).getByRole('region', { name: 'App for iPhone' })).toBeInTheDocument()
    expect(within(product).getByRole('region', { name: 'Studio' })).toBeInTheDocument()
  })

  it('says a unit with a team is a team, and one without a department', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    expect(within(header(await area('App'))).getByText('Team')).toBeInTheDocument()
    expect(within(header(await area('Studio'))).getByText('Department')).toBeInTheDocument()
  })

  it('says nothing of what waits in a unit for which the node says nothing, never 0', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    const studio = await area('Studio')
    expect(studio).not.toHaveTextContent(/waiting/)
    expect(await area('Labs')).not.toHaveTextContent(/waiting/)
  })

  it('draws each person and agent as a card with what they are in that area, and who they report to', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    const web = await area('Web')
    const carol = within(web).getByText('Carol').closest('li') as HTMLElement
    expect(carol).toHaveTextContent('Person')
    expect(carol).toHaveTextContent('Reports to Development lead')
    const appLead = within(await area('App')).getAllByText('App lead')[0]?.closest('li') as HTMLElement
    expect(appLead).toHaveTextContent('Team lead')
    expect(appLead).toHaveTextContent('Agent')
    expect(appLead).toHaveTextContent('Reports to Development lead')
    expect(within(await area('Studio')).getByText('Bob').closest('li')).toHaveTextContent('Reports to Alice')
  })

  it('draws the org’s head first in the org’s own area, with the people in no unit', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    const chart = await screen.findByRole('group', { name: 'Organization chart' })
    const top = chart.querySelector('.pc-org > .pc-body > .pc-cards') as HTMLElement
    const names = [...top.querySelectorAll('.pc-name')].map((name) => name.textContent)
    expect(names).toEqual(['Alice', 'Erin'])
    expect(top.querySelector('li')).toHaveTextContent('Head of the organization')
    expect(within(top).getByText('Erin').closest('li')).toHaveTextContent('Reports to Alice')
  })

  it('draws a head of several units in each of them, marked, and a copy says where they sit and has no line of its own', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    const dev = within(await area('Development'))
    const home = dev.getAllByText('Development lead')[0]?.closest('li') as HTMLElement
    expect(home).toHaveTextContent('Heads 2 units')
    expect(home).not.toHaveClass('is-copy')
    expect(home).toHaveTextContent('Department head')
    const copy = within(await area('Web')).getAllByText('Development lead')[0]?.closest('li') as HTMLElement
    expect(copy).toHaveClass('is-copy')
    expect(copy).toHaveTextContent('Heads 2 units')
    expect(copy).toHaveTextContent('Team lead')
    expect(copy).toHaveTextContent('Sits in Development')
    expect(copy).not.toHaveTextContent('Reports to')
    // The org's head heads the org and Product: marked the same.
    const alice = (await screen.findAllByText('Alice')).map((one) => one.closest('li')).filter((one): one is HTMLLIElement => one instanceof HTMLLIElement)
    expect(alice.filter((card) => card.textContent?.includes('Heads 2 units'))).toHaveLength(2)
  })

  it('marks a unit whose harness names a lead other than its head, by the lead’s name in the org when the node gives it', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    expect(await within(await area('Web')).findByText('The team’s runtime says its lead is Carol')).toBeInTheDocument()
    expect(within(await area('App')).queryByText(/runtime says/)).not.toBeInTheDocument()
  })

  it('names the head of a unit that names none: nobody', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    expect(within(await area('Studio')).getByText('No head')).toBeInTheDocument()
  })

  it('folds a unit on the viewer’s own act, and a folded unit still says what it holds and what waits in it', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    const dev = await area('Development')
    expect(within(dev).getByRole('region', { name: 'App' })).toBeInTheDocument()
    await user.click(within(dev).getByRole('button', { name: 'Fold Development' }))
    expect(within(dev).queryByRole('region', { name: 'App' })).not.toBeInTheDocument()
    expect(within(dev).queryByText('Carol')).not.toBeInTheDocument()
    expect(within(header(dev)).getByText('7 requests waiting')).toBeInTheDocument()
    expect(within(header(dev)).getByText('1 person, 2 agents')).toBeInTheDocument()
    const toggle = within(dev).getByRole('button', { name: 'Unfold Development' })
    expect(toggle).toHaveAttribute('aria-expanded', 'false')
    await user.click(toggle)
    expect(within(dev).getByRole('region', { name: 'App' })).toBeInTheDocument()
  })

  it('starts with every unit open, and folds or opens them all', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: createTestNode({ chart: 'large' }), enrolled: true })
    await area('Department 1')
    expect(screen.getAllByRole('button', { name: /^Fold (?!all)/ }).length).toBeGreaterThan(20)
    expect(screen.queryByRole('button', { name: /^Unfold (?!all)/ })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Unfold all' })).toBeDisabled()
    await user.click(screen.getByRole('button', { name: 'Fold all' }))
    expect(screen.queryByRole('button', { name: /^Fold (?!all)/ })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Fold all' })).toBeDisabled()
    expect((await screen.findAllByRole('button', { name: /^Unfold (?!all)/ })).length).toBeGreaterThan(0)
    await user.click(screen.getByRole('button', { name: 'Unfold all' }))
    expect(screen.queryByRole('button', { name: /^Unfold (?!all)/ })).not.toBeInTheDocument()
  })

  it('keeps what the viewer folded in this browser, and starts open where there is nothing kept', async () => {
    const user = userEvent.setup()
    const first = renderApp({ path: '/org', node: chartNode(), enrolled: true })
    await user.click(within(await area('Studio')).getByRole('button', { name: 'Fold Studio' }))
    first.unmount()
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    expect(await screen.findByRole('button', { name: 'Unfold Studio' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Fold Development' })).toBeInTheDocument()
  })

  it('reads right when the browser keeps nothing, or keeps what is not a list', async () => {
    window.localStorage.setItem('agency.orgchart.folded.acme', '{not json')
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    expect(await screen.findByRole('button', { name: 'Fold Studio' })).toBeInTheDocument()
  })

  it('draws a line for each of the reports to, over the areas, and fewer when a unit folds them away', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    await area('Product')
    const lines = (): number => document.querySelectorAll('.pc-lines path').length
    await waitFor(() => expect(lines()).toBe(5))
    await user.click(screen.getByRole('button', { name: 'Fold Development' }))
    // The lines of the cards inside it are gone, and the one that went from it to Alice now starts at its header.
    await waitFor(() => expect(lines()).toBe(3))
  })

  it('says in words, on each card, who it reports to, since a line is not the only way to read it', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    await area('Product')
    expect(screen.getAllByText(/^Reports to /).length).toBe(5)
  })

  it('reads in Japanese: the owner’s words for the roles, the mark of a head of several, and who it reports to', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true, locale: 'ja' })
    const web = await area('Web')
    expect(within(web).getAllByText('リーダー').length).toBeGreaterThan(0)
    expect(within(await area('Development')).getAllByText('部長').length).toBeGreaterThan(0)
    expect(screen.getAllByText('組織の長').length).toBe(1)
    expect(screen.getAllByText('2 つを兼務').length).toBe(4)
    expect(within(web).getByText('報告先: Development lead')).toBeInTheDocument()
    expect(within(header(await area('Product'))).getByText('部長: Alice')).toBeInTheDocument()
    expect(within(header(web)).getByText('リーダー: Development lead')).toBeInTheDocument()
    expect(within(header(await area('Product'))).getByText('組織のメンバー 3 人、エージェント 2 体')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Development を畳む' })).toBeInTheDocument()
  })
})

describe('where the chart of people and agents is not given', () => {
  it('is the chart of departments and teams, for a node that does not list the capability, and the node is not asked for the chart', async () => {
    const { client, asked } = clientOver(createTestNode())
    renderApp({ path: '/org', client, enrolled: true })
    expect(await screen.findByText('Led by Alice')).toBeInTheDocument()
    expect(asked).toContain('GET /api/about')
    expect(asked).not.toContain('GET /api/orgs/acme/chart')
  })

  it('is the chart of departments and teams where the node says it does not give it to this viewer (403, 404)', async () => {
    for (const status of [403, 404]) {
      const { client } = clientOver(chartNode(), new Response(JSON.stringify({ error: 'No.' }), { status, headers: { 'content-type': 'application/json' } }))
      const view = renderApp({ path: '/org', client, enrolled: true })
      expect(await screen.findByText('Led by Alice')).toBeInTheDocument()
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
      view.unmount()
    }
  })

  it('says a failure of the chart in place, with the reason, and does not draw the other chart over it', async () => {
    const { client } = clientOver(chartNode(), new Response(JSON.stringify({ error: 'The node is down.' }), { status: 503, headers: { 'content-type': 'application/json' } }))
    renderApp({ path: '/org', client, enrolled: true, retryDelays: [] })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node is down.')
    expect(screen.queryByText('Led by Alice')).not.toBeInTheDocument()
  })

  it('shows a skeleton until the node answers, not an empty chart', async () => {
    renderApp({ path: '/org', node: chartNode(), enrolled: true })
    expect(screen.queryByText('Nobody is on this chart yet.')).not.toBeInTheDocument()
    await area('Product')
  })

  it('refuses an answer it cannot draw, as a failure', async () => {
    const answer = new Response(JSON.stringify({ org: 'acme', label: 'Acme', version: 1, units: [{ id: 'a', label: 'A', parent: 'missing', holds: { people: 0, agents: 0 } }], members: [] }), { status: 200, headers: { 'content-type': 'application/json' } })
    const { client } = clientOver(chartNode(), answer)
    renderApp({ path: '/org', client, enrolled: true, retryDelays: [] })
    expect(await screen.findByRole('alert')).toHaveTextContent('bad unit before its parent')
  })

  it('asks a member the node hosts nothing, the node’s own words about itself included: the owner’s page is not opened for them', async () => {
    const node = createMockNode({ chart: 'sample', guest: { member: 'carol', label: 'Carol' } })
    const { client, asked } = clientOver(node)
    renderApp({ path: '/org', client, enrolled: true })
    await screen.findByRole('heading', { name: /./, level: 1 })
    await waitFor(() => expect(asked).toContain('GET /api/me'))
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(asked).not.toContain('GET /api/about')
    expect(asked).not.toContain('GET /api/orgs/acme/chart')
  })

  it('leaves the chart of every org as it is: orgs side by side, each opening its own chart of people', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample', moreOrgs: true }), enrolled: true })
    const all = await screen.findByRole('group', { name: 'Chart of every organization' })
    await user.click(within(all).getAllByRole('link').find((link) => link.textContent?.includes('OrganizationAcme')) as HTMLElement)
    expect(await area('Product')).toBeInTheDocument()
  })
})

describe('the chart of people and agents is one view, rooted at what a click focuses', () => {
  const crumbsOf = async (): Promise<string[]> => within(await screen.findByRole('navigation', { name: 'Where you are in the chart' })).getAllByRole('listitem').map((item) => item.textContent ?? '')

  it('roots the chart at a unit named in the address: its own head and people, and the units under it, with the way back up', async () => {
    renderApp({ path: '/org?org=acme&unit=dev', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Development' })).toBeInTheDocument()
    expect(await crumbsOf()).toEqual(['Acme', 'Product', 'Development'])
    const dev = await area('Development')
    expect(within(dev).getByRole('region', { name: 'App' })).toBeInTheDocument()
    expect(within(dev).getByRole('region', { name: 'Web' })).toBeInTheDocument()
    // What is not under it is not drawn: the org's own cards, the unit it sits in, and its sibling.
    expect(screen.queryByRole('region', { name: 'Product' })).not.toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Studio' })).not.toBeInTheDocument()
    expect(screen.queryByText('Erin')).not.toBeInTheDocument()
    // Its own name is where the viewer is, not a link; the units under it are links that focus them.
    expect(within(header(dev)).queryByRole('link', { name: 'Development' })).not.toBeInTheDocument()
    expect(within(header(within(dev).getByRole('region', { name: 'App' }))).getByRole('link', { name: 'App' })).toHaveAttribute('href', '/org?org=acme&unit=app')
  })

  it('focuses a unit from the chart by its name, and a team the same way: its people and AI agents are the cards in it, and its pages are links on its heading', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    await user.click(within(header(await area('Development'))).getByRole('link', { name: 'Development' }))
    expect(await screen.findByRole('heading', { level: 1, name: 'Development' })).toBeInTheDocument()
    await user.click(within(header(await area('App'))).getByRole('link', { name: 'App' }))
    expect(await screen.findByRole('heading', { level: 1, name: 'App' })).toBeInTheDocument()
    expect(await crumbsOf()).toEqual(['Acme', 'Product', 'Development', 'App'])
    const app = await area('App')
    expect(within(app).getByText('App lead').closest('li')).toHaveTextContent('Team lead')
    const pages = within(screen.getByRole('navigation', { name: 'Pages of this team' }))
    expect(pages.getByRole('link', { name: 'Participants and work' })).toHaveAttribute('href', '/people')
    expect(pages.getByRole('link', { name: 'Decisions' })).toHaveAttribute('href', '/desk?team=acme%2Fapp')
    expect(pages.getByRole('link', { name: 'Evaluation' })).toHaveAttribute('href', '/evaluation?org=acme')
    // Back up by the way it came, to the org.
    await user.click(within(screen.getByRole('navigation', { name: 'Where you are in the chart' })).getByRole('link', { name: 'Acme' }))
    expect(await screen.findByRole('region', { name: 'Product' })).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: 'Where you are in the chart' })).not.toBeInTheDocument()
  })

  it('draws a focused unit open whatever was folded: the root of the chart is never folded, and has no button to fold it', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    await user.click(within(header(await area('Development'))).getByRole('button', { name: 'Fold Development' }))
    expect(within(await area('Development')).queryByRole('region', { name: 'App' })).not.toBeInTheDocument()
    await user.click(within(header(await area('Development'))).getByRole('link', { name: 'Development' }))
    expect(await screen.findByRole('heading', { level: 1, name: 'Development' })).toBeInTheDocument()
    expect(within(await area('Development')).getByRole('region', { name: 'App' })).toBeInTheDocument()
    expect(within(header(await area('Development'))).queryByRole('button', { name: /Fold Development|Unfold Development/ })).not.toBeInTheDocument()
    // What was folded stays folded where it is not the root: the unit under it is still there to fold.
    expect(within(header(within(await area('Development')).getByRole('region', { name: 'App' }))).getByRole('button', { name: 'Fold App' })).toBeInTheDocument()
  })

  it('ends a line on the card inside a focused root, even when the root was folded', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    await user.click(within(header(await area('Development'))).getByRole('button', { name: 'Fold Development' }))
    await user.click(within(header(await area('Development'))).getByRole('link', { name: 'Development' }))
    await area('Development')
    await waitFor(() => expect(document.querySelectorAll('.pc-lines path').length).toBeGreaterThan(0))
  })

  it('says the pages of a team only on the team that is focused, not on a department or on the org', async () => {
    renderApp({ path: '/org?org=acme&unit=dev', node: createTestNode({ chart: 'sample' }), enrolled: true })
    await area('Development')
    expect(screen.queryByRole('navigation', { name: 'Pages of this team' })).not.toBeInTheDocument()
  })

  it('says a unit that the org does not have, with the way back to the org, and draws no chart for it', async () => {
    renderApp({ path: '/org?org=acme&unit=nowhere', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByText('This is not in this organization.')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Back to the whole organization' })).toHaveAttribute('href', '/org?org=acme')
    expect(screen.queryByRole('group', { name: 'Organization chart' })).not.toBeInTheDocument()
  })

  it('takes the team of an address from the old chart for a unit, which is what a team is here', async () => {
    renderApp({ path: '/org?org=acme&team=app', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'App' })).toBeInTheDocument()
  })

  it('has the way up to the chart of every org when the account has several, and in the chart of every org a unit’s name focuses it in its own org', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org?org=lab&unit=research', node: createTestNode({ chart: 'sample', moreOrgs: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Research' })).toBeInTheDocument()
    expect(await crumbsOf()).toEqual(['All organizations', 'Lab', 'Research'])
    await user.click(within(screen.getByRole('navigation', { name: 'Where you are in the chart' })).getByRole('link', { name: 'All organizations' }))
    const lab = await area('Lab')
    expect(within(header(within(lab).getByRole('region', { name: 'Research' }))).getByRole('link', { name: 'Research' })).toHaveAttribute('href', '/org?org=lab&unit=research')
  })

  it('reads in Japanese: the way back up and the pages of a team', async () => {
    renderApp({ path: '/org?org=acme&unit=app', node: createTestNode({ chart: 'sample' }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('navigation', { name: 'この図の中の位置' })).toBeInTheDocument()
    expect(within(screen.getByRole('navigation', { name: 'このチームのページ' })).getByRole('link', { name: 'メンバーの作業状況' })).toBeInTheDocument()
  })
})

describe('which org the chart of people and agents is for: one the node says is in units', () => {
  it('is drawn for an org the node says is in units (shape 2), and the chart of departments and teams is not', async () => {
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('region', { name: 'Product' })).toBeInTheDocument()
    expect(screen.queryByText('Led by Alice')).not.toBeInTheDocument()
    expect(document.querySelector('.orgchart')).toBeNull()
  })

  it.each([
    ['shape 1', 'shape1'],
    ['a shape of a later release (3), which this client does not know', 'shape3'],
    ['no shape at all, as a node that does not say it answers', 'noShape'],
  ] as const)('is the chart of departments and teams for an org the node gives %s: what the runtimes say of its teams is kept', async (_name, chart) => {
    renderApp({ path: '/org', node: createTestNode({ chart }), enrolled: true })
    expect(await screen.findByText('Led by Alice')).toBeInTheDocument()
    expect(await screen.findByText('4 agents, 2 working')).toBeInTheDocument()
    expect(document.querySelector('.pc')).toBeNull()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says a failure, not the other chart, for an answer whose shape is not a shape at all: a text, so the answer is refused', async () => {
    const node = createTestNode({ chart: 'sample' })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (!/\/api\/orgs\/acme\/chart$/.test(new URL(request.url, 'http://mock.local').pathname)) return answer
      return new Response(JSON.stringify({ ...((await answer.json()) as object), shape: '2' }), { status: 200, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org', node, client, enrolled: true, retryDelays: [] })
    expect(await screen.findByRole('alert')).toHaveTextContent('bad shape')
    expect(screen.queryByText('Led by Alice')).not.toBeInTheDocument()
  })
})

describe('which orgs the chart of every org is drawn for', () => {
  it('is drawn the new way when every org it reads is in units', async () => {
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample', moreOrgs: true }), enrolled: true })
    expect(await screen.findByRole('group', { name: 'Chart of every organization' })).toBeInTheDocument()
    await waitFor(() => expect(document.querySelectorAll('.pc-orgarea').length).toBe(3))
    expect(document.querySelector('.orgchart')).toBeNull()
  })

  it.each([
    ['shape 1', 'shape1'],
    ['shape 3, one of a later release', 'shape3'],
    ['no shape', 'noShape'],
  ] as const)('is the chart of departments and teams, as it is today, when the orgs are given with %s', async (_name, chart) => {
    renderApp({ path: '/org', node: createTestNode({ chart, moreOrgs: true }), enrolled: true })
    await waitFor(() => expect(document.querySelector('.orgchart.all')).not.toBeNull())
    expect(document.querySelector('.pc-all')).toBeNull()
  })

  /** The area of an org once what it is drawn with is in it: until then it says it is being read (and is another element). */
  const drawn = (label: string, selector: string): Promise<HTMLElement> =>
    waitFor(() => {
      const found = screen.getByRole('region', { name: label })
      expect(found.querySelector(selector)).not.toBeNull()
      return found
    })

  it.each([1, 3])('draws an org that says shape %i, not in units, as the chart of its departments and teams, in its own area, and the others as the chart of people', async (shape) => {
    const node = createTestNode({ chart: 'sample', moreOrgs: true })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (!/\/api\/orgs\/lab\/chart$/.test(new URL(request.url, 'http://mock.local').pathname)) return answer
      return new Response(JSON.stringify({ ...((await answer.json()) as object), shape }), { status: 200, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org', node, client, enrolled: true })
    await drawn('Acme', '.pc')
    const lab = await drawn('Lab', '.orgchart')
    expect(lab.querySelector('.pc')).toBeNull()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('draws a team that holds teams with its teams inside it, beside an org that is not in units', async () => {
    const node = createTestNode({ chart: 'sample', moreOrgs: true })
    const holding = {
      org: 'acme', label: 'Acme', version: 32, shape: 2, head: 'owner',
      units: [
        { id: 'agency-dev', label: 'Agency 開発部', team: { node: 'https://node.example.com' }, holds: { people: 1, agents: 6 } },
        ...['seal', 'atlas'].map((id) => ({ id, label: `${id} チーム`, parent: 'agency-dev', team: { node: 'https://node.example.com' }, holds: { people: 0, agents: 2 } })),
      ],
      members: [{ id: 'owner', label: 'Owner', kind: 'person', heads: [] }],
    }
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } })
      if (path === '/api/orgs/acme/chart') return json(holding)
      const answer = await node.handle(request)
      return path === '/api/orgs/lab/chart' ? json({ ...((await answer.json()) as object), shape: 1 }) : answer
    })
    renderApp({ path: '/org', node, client, enrolled: true })
    const acme = await drawn('Acme', '.pc')
    const dev = within(acme).getByRole('region', { name: 'Agency 開発部' })
    for (const label of ['seal チーム', 'atlas チーム']) expect(within(dev).getByRole('region', { name: label })).toBeInTheDocument()
    await drawn('Lab', '.orgchart')
  })
})

describe('the chart of every org, drawn the same way', () => {
  const everyOrg = (chart: 'sample' | 'partial' = 'sample') => createTestNode({ chart, moreOrgs: true })

  /** The area of an org once its chart is in it: until then the area says it is being read. */
  const readyOrg = (label: string): Promise<HTMLElement> =>
    waitFor(() => {
      const found = screen.getByRole('region', { name: label })
      expect(found.querySelector('.pc')).not.toBeNull()
      return found
    })

  it('draws one area for each org, each as that org’s own chart: its units as areas, its people and AI agents as cards', async () => {
    renderApp({ path: '/org', node: everyOrg(), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'All your organizations' })).toBeInTheDocument()
    const orgs = await Promise.all(['Acme', 'Lab', 'Club'].map(readyOrg))
    expect(orgs.map((one) => one.querySelector('.pc-orgtitle')?.textContent)).toEqual(['Acme', 'Lab', 'Club'])
    // The units of an org are in its area, and no other: Garden is the Club's, Research the Lab's.
    expect(within(orgs[2] as HTMLElement).getByRole('region', { name: 'Garden' })).toBeInTheDocument()
    expect(within(orgs[1] as HTMLElement).queryByRole('region', { name: 'Garden' })).not.toBeInTheDocument()
    expect(within(orgs[1] as HTMLElement).getByRole('region', { name: 'Research' })).toBeInTheDocument()
    // A card says what the person or agent is where it is drawn, and who they report to, as in an org's own chart.
    const gwen = within(orgs[2] as HTMLElement).getByText('Gwen').closest('li') as HTMLElement
    expect(within(gwen).getByText('Reports to Gus')).toBeInTheDocument()
    expect(within(orgs[2] as HTMLElement).getByText('Clara').closest('li')).toHaveTextContent('Head of the organization')
  })

  it('says what waits in a unit, as an org’s own chart does, and nothing for a unit the node says nothing of', async () => {
    renderApp({ path: '/org', node: everyOrg(), enrolled: true })
    const club = await readyOrg('Club')
    expect(within(within(club).getByRole('region', { name: 'Garden' }).querySelector(':scope > .pc-head') as HTMLElement).getByText('0 requests waiting')).toBeInTheDocument()
    expect(within(club).getByRole('region', { name: 'Shop' })).not.toHaveTextContent(/waiting/)
  })

  it('says in each org’s heading what waits for the viewer in its teams, as the other charts do, and that some could not be read when a team could not', async () => {
    renderApp({ path: '/org', node: everyOrg(), enrolled: true })
    const bar = async (label: string): Promise<HTMLElement> => (await readyOrg(label)).querySelector('.pc-orgbar') as HTMLElement
    await waitFor(async () => expect(await bar('Lab')).toHaveTextContent('1 request waits for you'))
    // Acme's sample chart has teams that the mock node has no view of, and the Club one that cannot be read: a sum of the others would pass for the whole.
    await waitFor(async () => expect(await bar('Acme')).toHaveTextContent('Some teams could not be read'))
    await waitFor(async () => expect(await bar('Club')).toHaveTextContent('Some teams could not be read'))
  })

  it('opens an org’s own chart from its area', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: everyOrg(), enrolled: true })
    const lab = await readyOrg('Lab')
    await user.click(within(lab).getByRole('link', { name: 'Open the chart of Lab' }))
    expect(await screen.findByRole('heading', { level: 1, name: 'Lab organization' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Club' })).not.toBeInTheDocument()
  })

  it('folds an org’s units on their own: folding one org leaves the others open', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/org', node: everyOrg(), enrolled: true })
    const lab = await readyOrg('Lab')
    const club = await readyOrg('Club')
    await user.click(within(lab).getByRole('button', { name: 'Fold all' }))
    expect(within(lab).getByRole('button', { name: 'Unfold Research' })).toHaveAttribute('aria-expanded', 'false')
    expect(within(club).getByRole('button', { name: 'Fold Garden' })).toHaveAttribute('aria-expanded', 'true')
    // What a folded unit holds is still said.
    expect(within(lab).getByRole('region', { name: 'Research' })).toHaveTextContent('1 person, 1 agent')
  })

  it('draws an org whose chart of people is not given to the viewer as its departments and teams, and the others as the chart of people', async () => {
    renderApp({ path: '/org', node: everyOrg('partial'), enrolled: true })
    // The node does not give the Club's chart of people (403): the Club is drawn as the chart of its departments and teams, and the others as the chart of people.
    await waitFor(() => {
      const club = screen.getByRole('region', { name: 'Club' })
      expect(club.querySelector('.orgchart')).not.toBeNull()
      expect(club.querySelector('.pc')).toBeNull()
    })
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(within(await readyOrg('Lab')).getByRole('region', { name: 'Research' })).toBeInTheDocument()
  })

  it('is the chart of departments and teams, as one org’s is, where the node gives the viewer no org’s chart', async () => {
    renderApp({ path: '/org', node: createTestNode({ moreOrgs: true }), enrolled: true })
    expect(await screen.findByRole('group', { name: 'Chart of every organization' })).toBeInTheDocument()
    expect(document.querySelector('.pc-all')).toBeNull()
  })

  it('is the chart of departments and teams where the node lists the capability but gives the viewer no org’s chart (403 or 404 for every org), and not where it gives one', async () => {
    const node = everyOrg()
    const refuse = (status: number) =>
      createApiClient((request) =>
        /\/api\/orgs\/[^/]+\/chart$/.test(new URL(request.url, 'http://mock.local').pathname) ? Promise.resolve(new Response(JSON.stringify({ error: 'No.' }), { status, headers: { 'content-type': 'application/json' } })) : node.handle(request),
      )
    for (const status of [403, 404]) {
      const view = renderApp({ path: '/org', node, client: refuse(status), enrolled: true })
      expect(await screen.findByRole('group', { name: 'Chart of every organization' })).toBeInTheDocument()
      await waitFor(() => expect(screen.getAllByRole('link').some((link) => link.textContent?.includes('OrganizationAcme'))).toBe(true))
      expect(document.querySelector('.pc-all')).toBeNull()
      view.unmount()
    }
  })

  it('reads in Japanese with the owner’s words', async () => {
    renderApp({ path: '/org', node: everyOrg(), enrolled: true, locale: 'ja' })
    const lab = await readyOrg('Lab')
    expect(within(lab).getByRole('link', { name: 'Lab の図を開く' })).toBeInTheDocument()
    expect(within(lab).getByRole('button', { name: 'すべて畳む' })).toBeInTheDocument()
  })
})
