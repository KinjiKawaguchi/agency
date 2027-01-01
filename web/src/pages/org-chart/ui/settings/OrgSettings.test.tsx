import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { OrgChart } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { partInfo } from '@/shared/partInfo'
import { convergenceWith, manyLate } from '@/test/nodesBehind'
import { playPopovers } from '@/test/popovers'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

type Viewer = 'owner' | 'member' | 'guest'

interface How {
  viewer?: Viewer
  locale?: 'en' | 'ja'
  chart?: (chart: OrgChart) => OrgChart
  draftStatus?: number
  /** What the draft waits for before the node gives it. */
  draftAfter?: Promise<void>
  moreOrgs?: true
  /** How many nodes of the organization are behind. */
  lateCount?: number
}

const PATH = '/org/acme?settings=true'

function show(path: string, { viewer = 'owner', locale = 'en', chart = (one) => one, draftStatus, draftAfter, moreOrgs, lateCount }: How = {}) {
  const node = createTestNode({ chart: 'sample', ...(lateCount !== undefined && { convergence: true }), ...(moreOrgs && { moreOrgs }) })
  const drafts: string[] = []
  const client = createApiClient(async (request) => {
    const endpoint = new URL(request.url).pathname
    if (endpoint.includes('/draft')) drafts.push(request.method + ' ' + endpoint)
    if (endpoint.endsWith('/draft')) await draftAfter
    if (draftStatus !== undefined && endpoint.endsWith('/draft')) return Response.json({ error: 'approvals are off' }, { status: draftStatus })
    if (endpoint === '/api/orgs/acme/convergence') return Response.json(convergenceWith(manyLate(lateCount ?? 0)))
    const response = await node.handle(request)
    if (endpoint === '/api/orgs/acme/chart') return Response.json(chart(await response.json() as OrgChart))
    if (endpoint !== '/api/me' || viewer === 'owner') return response
    const me = await response.json()
    return Response.json(viewer === 'guest' ? { ...me, guest: { org: 'acme', member: 'me' } } : { ...me, orgs: me.orgs.map((one: object) => ({ ...one, isRoot: false })) })
  })
  const { history } = renderApp({ path, node, client, locale, enrolled: true })
  return { history, drafts, user: userEvent.setup() }
}

const settings = async (name = 'Acme settings') => within(await screen.findByRole('article', { name }))
const valueOf = (page: Awaited<ReturnType<typeof settings>>, name: string) => (page.getByText(name, { selector: 'dt' }).nextElementSibling as HTMLElement)
/** The words behind the mark of a value. */
async function behind(page: Awaited<ReturnType<typeof settings>>, user: ReturnType<typeof userEvent.setup>, label: string) {
  await user.click(await page.findByRole('button', { name: label }))
  return screen.findByRole('dialog', { name: label })
}

// Until its file is here, another button stands in the place of a mark: a test could find that one, and press it when it is gone.
beforeAll(() => partInfo.load())

describe('the settings of the organization itself', () => {
  beforeEach(() => {
    window.localStorage.clear()
    playPopovers()
  })

  it('opens from the name in the row, marks the row, and closes back to the chart', async () => {
    const { user, history, drafts } = show('/org')
    await user.click(await screen.findByRole('button', { name: 'Acme' }))
    const page = await settings()
    expect(history.location.pathname + history.location.search).toMatch(/^\/org\/acme\?.*settings=true/)
    expect(screen.getByRole('button', { name: 'Acme' })).toHaveAttribute('aria-current', 'true')
    expect(valueOf(page, 'Name')).toHaveTextContent(/^Acme$/)
    expect(valueOf(page, 'Lead')).toHaveTextContent('AliceProduct')
    expect(within(page.getByRole('region', { name: 'Subteams' })).getAllByRole('listitem').map((one) => one.textContent)).toEqual(['Product'])
    await user.click(page.getAllByRole('button', { name: 'Close settings' })[0] as HTMLElement)
    await waitFor(() => expect(screen.queryByRole('article', { name: 'Acme settings' })).toBeNull())
    expect(history.location.search).not.toContain('settings')
    expect(drafts).toEqual([])
  })

  it('opens the unit, the person or the seat that the address names as well, and not the settings', async () => {
    show('/org/acme/dev?settings=true')
    expect(await screen.findByRole('heading', { level: 2, name: 'Development' })).toBeInTheDocument()
    expect(screen.queryByRole('article', { name: 'Acme settings' })).toBeNull()
  })

  it.each([
    ['en', 'Acme settings', 'About “Name”', 'It can’t be changed for now.', 'About “Lead”', 'Change it on the home node with the command agency org-head.'],
    ['ja', 'Acmeの設定', '「名前」について', '今は変更できません。', '「責任者」について', 'ホームノードのコマンド agency org-head で変更します。'],
  ] as const)('tells the owner behind a mark how the name and the head are changed (%s)', async (locale, title, name, nameWords, head, headWords) => {
    const { user } = show(PATH, { locale })
    const page = await settings(title)
    expect(await behind(page, user, name)).toHaveTextContent(nameWords)
    expect(await behind(page, user, head)).toHaveTextContent(headWords)
  })

  it('names no command for the head of an organization that is not written in units, and offers no change', async () => {
    const { user } = show(PATH, { chart: ({ shape: _shape, ...chart }) => ({ ...chart, shape: 1 }) })
    const page = await settings()
    expect(await behind(page, user, 'About “Lead”')).toHaveTextContent('It can’t be changed for now.')
    expect(page.queryByRole('button', { name: 'Add a team' })).toBeNull()
  })

  it('shows a member who does not hold the organization the same values, with no button for a change and no mark', async () => {
    const { drafts, user } = show(PATH, { viewer: 'member', chart: (chart) => ({ ...chart, head: 'bob' }) })
    const page = await settings()
    expect(valueOf(page, 'Name')).toHaveTextContent(/^Acme$/)
    expect(valueOf(page, 'Lead')).toHaveTextContent('BobStudio')
    expect(page.getByText('Product', { selector: 'li span' })).toBeInTheDocument()
    const buttons = () => page.getAllByRole('button').map((one) => one.getAttribute('aria-label') ?? one.textContent)
    expect(new Set(buttons())).toEqual(new Set(['Back to the chart', 'Close settings']))
    await user.click(page.getByRole('tab', { name: 'Agents' }))
    expect(new Set(buttons())).toEqual(new Set(['Back to the chart', 'Close settings']))
    expect(drafts).toEqual([])
  })

  it('is not opened for a guest, who is taken to the inbox', async () => {
    const { history, drafts } = show(PATH, { viewer: 'guest' })
    await waitFor(() => expect(history.location.pathname).toBe('/desk'))
    expect(screen.queryByRole('article', { name: 'Acme settings' })).toBeNull()
    expect(drafts).toEqual([])
  })

  it('opens the settings of the organization whose row is pressed, where there are several', async () => {
    const { user, history } = show('/org', { moreOrgs: true })
    // Each organization is drawn when it was read, in any order: a row is looked for anew until its own is there.
    const rowOf = (name: string) => waitFor(() => within(screen.getByRole('region', { name })).getByRole('button', { name }))
    await user.click(await rowOf('Lab'))
    await settings('Lab settings')
    expect(history.location.pathname).toBe('/org/lab')
    expect(await rowOf('Lab')).toHaveAttribute('aria-current', 'true')
    expect(await rowOf('Acme')).not.toHaveAttribute('aria-current')
    await user.click(await rowOf('Acme'))
    await settings()
    expect(screen.queryByRole('article', { name: 'Lab settings' })).toBeNull()
  })

  it('says so where the node gives no head, no team and no agent', async () => {
    const { user } = show(PATH, { chart: ({ head: _head, viewer: _viewer, ...chart }) => ({ ...chart, units: [], members: [], seats: [] }) })
    const page = await settings()
    expect(valueOf(page, 'Lead')).toHaveTextContent(/^Not set/)
    expect(page.getByText('No subteams')).toBeInTheDocument()
    await user.click(page.getByRole('tab', { name: 'Agents' }))
    expect(page.getByText('No agents')).toBeInTheDocument()
  })

  it('lists the agents that are in no team, and no other, with nothing to add or take out', async () => {
    const { user } = show(PATH, { chart: (chart) => ({ ...chart, members: [...chart.members, { id: 'spare', label: 'Spare', kind: 'agent', heads: [] }] }) })
    const page = await settings()
    await user.click(page.getByRole('tab', { name: 'Agents' }))
    const part = within(page.getByRole('region', { name: 'Agents' }))
    expect(part.getAllByRole('listitem').map((one) => one.textContent)).toEqual([expect.stringContaining('Spare')])
    expect(part.queryByRole('button')).toBeNull()
  })
})

describe('a team that the owner adds at the top', () => {
  beforeEach(() => {
    window.localStorage.clear()
    playPopovers()
  })

  async function add(page: Awaited<ReturnType<typeof settings>>, user: ReturnType<typeof userEvent.setup>, label: string) {
    const opener = page.getByRole('button', { name: 'Add a team' })
    await user.click(opener)
    // The tests' page does not open the popover that a button names.
    act(() => document.getElementById(opener.getAttribute('popovertarget') as string)?.showPopover())
    const picker = within(await screen.findByRole('dialog', { name: 'Add a team' }))
    await user.type(picker.getByRole('searchbox', { name: 'Team name' }), label)
    return picker.getByRole('button', { name: 'Add' })
  }

  it('begins the draft with the first name, adds it once, goes on with a second and takes one back', async () => {
    const { user, drafts } = show(PATH)
    const page = await settings()
    expect(drafts).toEqual([])
    await user.click(await add(page, user, 'Legal'))
    expect(await page.findByRole('button', { name: 'Undo adding Legal' })).toBeInTheDocument()
    expect(page.getAllByText('Legal')).toHaveLength(1)
    // The chart beside it stays as it is, and marks the organization.
    expect(screen.getByRole('button', { name: 'Acme' })).toHaveAccessibleDescription('Changed')
    expect(screen.getByRole('button', { name: 'Change the organization' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Move Product' })).toBeNull()
    expect(await page.findByText('1 change')).toBeInTheDocument()
    await user.click(await add(page, user, 'Sales'))
    expect(await page.findByText('2 changes')).toBeInTheDocument()
    await user.click(page.getByRole('button', { name: 'Undo adding Legal' }))
    expect(await page.findByText('1 change')).toBeInTheDocument()
    expect(drafts).toEqual(['GET /api/orgs/acme/draft'])
    await user.click(page.getByRole('tab', { name: 'Agents' }))
    expect(page.getByRole('button', { name: 'Check' })).toBeInTheDocument()
    await user.click(page.getByRole('button', { name: 'Check' }))
    expect(within(await screen.findByRole('dialog', { name: 'Check the changes' })).getByText(/Sales/)).toBeInTheDocument()
    expect(drafts.some((one) => one.endsWith('/approve'))).toBe(false)
  })

  it('keeps the draft when the settings are closed, and has it again once they are open', async () => {
    const { user, drafts } = show(PATH)
    const page = await settings()
    await user.click(await add(page, user, 'Legal'))
    await page.findByText('1 change')
    await user.click(page.getAllByRole('button', { name: 'Close settings' })[0] as HTMLElement)
    await waitFor(() => expect(screen.queryByRole('article', { name: 'Acme settings' })).toBeNull())
    expect(screen.getByText('1 change')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Acme' }))
    expect(await (await settings()).findByRole('button', { name: 'Undo adding Legal' })).toBeInTheDocument()
    expect(screen.getAllByText('1 change')).toHaveLength(1)
    expect(drafts).toEqual(['GET /api/orgs/acme/draft'])
  })

  it('ends the draft with the only team that is taken back, and begins another with the next one', async () => {
    const { user, drafts } = show(PATH)
    const page = await settings()
    await user.click(await add(page, user, 'Legal'))
    await user.click(await page.findByRole('button', { name: 'Undo adding Legal' }))
    await waitFor(() => expect(page.queryByText('Legal')).toBeNull())
    expect(drafts).toHaveLength(1)
    await user.click(await add(page, user, 'Sales'))
    expect(await page.findByRole('button', { name: 'Undo adding Sales' })).toBeInTheDocument()
    expect(page.queryByText('Legal')).toBeNull()
    expect(drafts).toHaveLength(2)
  })

  it('stays with the chart that is being edited when its only change is taken back in the settings', async () => {
    const { user, drafts } = show('/org')
    await user.click(await screen.findByRole('button', { name: 'Change the organization' }))
    await screen.findByRole('button', { name: 'Move Product' })
    await user.click(screen.getByRole('button', { name: 'Acme' }))
    const page = await settings()
    await user.click(await add(page, user, 'Legal'))
    await user.click(await page.findByRole('button', { name: 'Undo adding Legal' }))
    await waitFor(() => expect(page.queryByText('Legal')).toBeNull())
    expect(screen.getByRole('button', { name: 'Move Product' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Finish editing' })).toBeInTheDocument()
    expect(drafts).toHaveLength(1)
  })

  it.each([undefined, true] as const)('is not added later when the settings are closed before the draft is there (several organizations: %s)', async (moreOrgs) => {
    let give = (): void => undefined
    const draftAfter = new Promise<void>((resolve) => (give = resolve))
    const { user, drafts } = show(PATH, { draftAfter, ...(moreOrgs && { moreOrgs }) })
    const page = await settings()
    await user.click(await add(page, user, 'Legal'))
    await waitFor(() => expect(drafts).toHaveLength(1))
    await user.click(page.getAllByRole('button', { name: 'Close settings' })[0] as HTMLElement)
    await waitFor(() => expect(screen.queryByRole('article', { name: 'Acme settings' })).toBeNull())
    await act(async () => give())
    await user.click(await screen.findByRole('button', { name: 'Acme' }))
    const again = await settings()
    expect(await again.findByRole('button', { name: 'Add a team' })).toBeInTheDocument()
    expect(again.queryByText('Legal')).toBeNull()
    expect(screen.queryByText('1 change')).toBeNull()
    await user.click(await add(again, user, 'Sales'))
    expect(await again.findByText('1 change')).toBeInTheDocument()
    expect(again.queryByText('Legal')).toBeNull()
  })

  it('adds nothing to a draft that is behind the chart, and says why', async () => {
    const { user } = show(PATH, { chart: (chart) => ({ ...chart, version: 9999 }) })
    const page = await settings()
    await user.click(await add(page, user, 'Legal'))
    expect(await page.findByRole('alert')).toHaveTextContent(/organization has changed/)
    expect(page.queryByText('Legal')).toBeNull()
    expect(page.queryByRole('button', { name: 'Check' })).toBeNull()
  })

  it('takes no name that a team has', async () => {
    const { user } = show(PATH)
    expect(await add(await settings(), user, 'Labs')).toBeDisabled()
    expect(screen.getByRole('alert')).toHaveTextContent('There is a team with this name.')
  })

  it('says on the page why the node takes no draft, and has the list back once that is closed', async () => {
    const { user } = show(PATH, { draftStatus: 409 })
    const page = await settings()
    await user.click(await add(page, user, 'Legal'))
    expect(await page.findByRole('alert')).toHaveTextContent('approvals are off')
    await user.click(page.getByRole('button', { name: 'Back to chart' }))
    expect(await page.findByRole('button', { name: 'Add a team' })).toBeInTheDocument()
    expect(page.getByText('Product', { selector: 'li span' })).toBeInTheDocument()
  })
})

describe('the nodes that are behind, in the settings of the organization', () => {
  it.each([
    [1, /^Node 1 has been behind on the organization’s changes since /],
    [3, /^3 nodes are behind on the organization’s changes$/],
    [40, /^40 nodes are behind on the organization’s changes$/],
  ])('are said to the owner in one line (%i)', async (lateCount, said) => {
    const { user } = show(PATH, { lateCount })
    const page = await settings()
    const line = within(await page.findByRole('status')).getAllByRole('button')
    expect(line[0]).toHaveTextContent(said)
    await user.click(line[0]!)
    expect(await screen.findByRole('dialog', { name: 'About the nodes' })).toHaveTextContent(/teams run by the older members and permissions\./)
  })

  it('are those of the organization alone, where the owner has several', async () => {
    show(PATH, { lateCount: 1, moreOrgs: true })
    expect(await (await settings()).findByText(/^Node 1 has been behind/)).toBeInTheDocument()
  })

  it('are not said while every node is up to date', async () => {
    show(PATH, { lateCount: 0 })
    const page = await settings()
    await page.findByText('Product', { selector: 'li span' })
    await act(() => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(page.queryByText(/behind on the organization/)).toBeNull()
    expect(page.queryByRole('status')).toBeNull()
  })
})
