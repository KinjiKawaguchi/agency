import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const OTHER_ORGS = ['lab', 'club']
const OWN_ORG = 'acme'

/** A node whose other orgs answer the members and the history as the account's own org does, so that every org of the account can be read. */
function everyOrgReadable(options: { members?: boolean; history?: number }) {
  const node = createTestNode({ ...options, moreOrgs: true })
  const client = createApiClient(async (request) => {
    const url = new URL(request.url, 'http://mock.local')
    const other = OTHER_ORGS.find((org) => url.pathname.startsWith(`/api/orgs/${org}/`))
    if (other === undefined) return node.handle(request)
    const own = new Request(new URL(url.pathname.replace(`/api/orgs/${other}/`, `/api/orgs/${OWN_ORG}/`) + url.search, 'http://mock.local'), request)
    const answer = await node.handle(own)
    const body: unknown = await answer.json()
    return new Response(JSON.stringify(typeof body === 'object' && body !== null && 'org' in body ? { ...body, org: other } : body), { status: answer.status, headers: { 'content-type': 'application/json' } })
  })
  return { node, client }
}

const orgFilter = () => within(screen.getByRole('group', { name: 'Organization' }))

describe.each([
  { row: 'members', options: { members: true }, mark: 'Open seats' },
  { row: 'history', options: { history: 2 }, mark: 'Version 2' },
])('the $row row of an account that belongs to more than one org', ({ row, options, mark }) => {
  it('shows every org the owner can read by default, each under its name', async () => {
    const { node, client } = everyOrgReadable(options)
    renderApp({ path: `/settings?item=${row}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    expect(screen.getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent).filter((name) => ['Lab', 'Club'].includes(name ?? ''))).toEqual(['Lab', 'Club'])
    expect(orgFilter().getAllByRole('button').every((chip) => chip.getAttribute('aria-pressed') === 'false')).toBe(true)
  })

  it('shows one org when it is chosen in the filter, keeps the choice, and shows every org again in one step', async () => {
    const user = userEvent.setup()
    const { node, client } = everyOrgReadable(options)
    const first = renderApp({ path: `/settings?item=${row}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    await user.click(orgFilter().getByRole('button', { name: 'Lab' }))
    expect(screen.queryByRole('heading', { level: 3, name: 'Club' })).not.toBeInTheDocument()
    first.unmount()

    renderApp({ path: `/settings?item=${row}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    expect(orgFilter().getByRole('button', { name: 'Lab' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByRole('heading', { level: 3, name: 'Club' })).not.toBeInTheDocument()
    await user.click(orgFilter().getByRole('button', { name: 'Lab' }))
    expect(await screen.findByRole('heading', { level: 3, name: 'Club' })).toBeInTheDocument()
  })
})

describe('the members and the history rows', () => {
  const marks = { members: 'Open seats', history: 'Version 2' }
  it.each([
    { chosenOn: 'members', then: 'history', mark: 'Version 2' },
    { chosenOn: 'history', then: 'members', mark: 'Open seats' },
  ] as const)('keep a choice each: an org chosen on the $chosenOn row does not narrow the $then row, and it keeps its own', async ({ chosenOn, then, mark }) => {
    const user = userEvent.setup()
    const { node, client } = everyOrgReadable({ members: true, history: 2 })
    const first = renderApp({ path: `/settings?item=${chosenOn}`, node, client, enrolled: true })
    await screen.findAllByText(marks[chosenOn])
    await user.click(orgFilter().getByRole('button', { name: 'Lab' }))
    expect(screen.queryByRole('heading', { level: 3, name: 'Club' })).not.toBeInTheDocument()
    first.unmount()

    const other = renderApp({ path: `/settings?item=${then}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    expect(orgFilter().getAllByRole('button').every((chip) => chip.getAttribute('aria-pressed') === 'false')).toBe(true)
    expect(await screen.findByRole('heading', { level: 3, name: 'Club' })).toBeInTheDocument()
    other.unmount()

    renderApp({ path: `/settings?item=${chosenOn}`, node, client, enrolled: true })
    await screen.findAllByText(marks[chosenOn])
    expect(orgFilter().getByRole('button', { name: 'Lab' })).toHaveAttribute('aria-pressed', 'true')
  })
})
