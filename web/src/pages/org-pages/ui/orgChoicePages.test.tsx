import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// The pages are loaded when they are opened: they are imported here, where no wait of a test counts it (src/test/warmPages.ts).
beforeAll(async () => {
  await Promise.all([import('./OrgPages'), import('./members/MembersSection'), import('./history/HistorySection')])
})

const OTHER_ORGS = ['lab', 'club']
const OWN_ORG = 'acme'

/** A node whose other orgs answer the members and the history as the account's own org does, so that every org of the account can be read. */
function everyOrgReadable(options: { members?: boolean; history?: number; claims?: 'none' }) {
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
  { row: 'members', options: { members: true }, mark: 'Dan (finance)' },
  { row: 'history', options: { history: 2 }, mark: '#1' },
])('the $row page of an account that belongs to more than one org', ({ row, options, mark }) => {
  it('shows every org the owner can read by default, each under its name', async () => {
    const { node, client } = everyOrgReadable(options)
    renderApp({ path: `/org?page=${row}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    expect(screen.getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent).filter((name) => ['Lab', 'Club'].includes(name ?? ''))).toEqual(['Lab', 'Club'])
    expect(orgFilter().getAllByRole('button').every((chip) => chip.getAttribute('aria-pressed') === 'false')).toBe(true)
  })

  it('shows one org when it is chosen in the filter, keeps the choice, and shows every org again in one step', async () => {
    const user = userEvent.setup()
    const { node, client } = everyOrgReadable(options)
    const first = renderApp({ path: `/org?page=${row}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    await user.click(orgFilter().getByRole('button', { name: 'Lab' }))
    expect(screen.queryByRole('heading', { level: 3, name: 'Club' })).not.toBeInTheDocument()
    first.unmount()

    renderApp({ path: `/org?page=${row}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    expect(orgFilter().getByRole('button', { name: 'Lab' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByRole('heading', { level: 3, name: 'Club' })).not.toBeInTheDocument()
    await user.click(orgFilter().getByRole('button', { name: 'Lab' }))
    expect(await screen.findByRole('heading', { level: 3, name: 'Club' })).toBeInTheDocument()
  })
})

describe('a claim link just made in a row of one org', () => {
  it('is still there after another org was chosen in the filter, and its org goes with the form once that is closed', async () => {
    const user = userEvent.setup()
    const { node, client } = everyOrgReadable({ members: true, claims: 'none' })
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await screen.findAllByText('Dan (finance)')
    const own = within(await screen.findByRole('region', { name: 'Acme' }))
    await user.click(await own.findByRole('button', { name: 'Invite Dan (finance)' }))
    await user.type(await own.findByLabelText('Their email address'), 'dan@example.com{Enter}')
    const link = await own.findByText(/claim#code=/)
    await user.click(orgFilter().getByRole('button', { name: 'Club' }))
    expect(link).toBeInTheDocument()
    expect(link).not.toBeVisible()
    expect(screen.queryByRole('region', { name: 'Acme' })).not.toBeInTheDocument()
    await user.click(orgFilter().getByRole('button', { name: 'Acme' }))
    expect(link).toBeVisible()
    await user.click(within(link.closest('li') as HTMLElement).getByRole('button', { name: 'Close' }))
    await user.click(orgFilter().getByRole('button', { name: 'Acme' }))
    expect(screen.queryByRole('heading', { level: 3, name: 'Acme', hidden: true })).not.toBeInTheDocument()
  })
})

describe('the members and the history pages', () => {
  const marks = { members: 'Dan (finance)', history: '#1' }
  it.each([
    { chosenOn: 'members', then: 'history', mark: '#1' },
    { chosenOn: 'history', then: 'members', mark: 'Dan (finance)' },
  ] as const)('keep a choice each: an org chosen on the $chosenOn page does not narrow the $then page, and it keeps its own', async ({ chosenOn, then, mark }) => {
    const user = userEvent.setup()
    const { node, client } = everyOrgReadable({ members: true, history: 2 })
    const first = renderApp({ path: `/org?page=${chosenOn}`, node, client, enrolled: true })
    await screen.findAllByText(marks[chosenOn])
    await user.click(orgFilter().getByRole('button', { name: 'Lab' }))
    expect(screen.queryByRole('heading', { level: 3, name: 'Club' })).not.toBeInTheDocument()
    first.unmount()

    const other = renderApp({ path: `/org?page=${then}`, node, client, enrolled: true })
    await screen.findAllByText(mark)
    expect(orgFilter().getAllByRole('button').every((chip) => chip.getAttribute('aria-pressed') === 'false')).toBe(true)
    expect(await screen.findByRole('heading', { level: 3, name: 'Club' })).toBeInTheDocument()
    other.unmount()

    renderApp({ path: `/org?page=${chosenOn}`, node, client, enrolled: true })
    await screen.findAllByText(marks[chosenOn])
    expect(orgFilter().getByRole('button', { name: 'Lab' })).toHaveAttribute('aria-pressed', 'true')
  })
})
