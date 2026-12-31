import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sampleMembers from '../../../../../testdata/client/org-members.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import type { Me } from '@/api/clientApi'
import { heldNode } from '@/test/heldNode'
import { phoneWidth } from '@/test/phoneWidth'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { isOrgPage } from '..'
import { ROWS } from './rows'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const everyPage = () => createTestNode({ chart: 'sample', members: true, history: 3, plugins: 'sample', recoveryKeys: { acme: { isSet: true } } })
/** A node that has the chart, and none of the other pages: it holds the root key of no org. */
const onlyChart = () => {
  const node = createTestNode({ chart: 'sample' })
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (new URL(request.url, 'http://mock.local').pathname !== '/api/me') return answer
    const me = (await answer.json()) as Me
    return Response.json({ ...me, orgs: me.orgs.map((org) => ({ ...org, isRoot: false })) })
  })
  return { node, client }
}
/** The names of the pages under an entry of the main menu. */
const pagesUnder = (entry: string): string[] => within(screen.getByRole('list', { name: entry })).getAllByRole('link').map((link) => link.textContent ?? '')
/** The name of the open page, where it opens the other pages. */
const pageName = (name: string) => screen.findByRole('button', { name })
/** The list the name opens: the browser hides it until it is pressed, and the tests' page has no way to open one. */
const pagesOf = (button: HTMLElement): HTMLElement => document.getElementById(button.getAttribute('popovertarget') ?? '') as HTMLElement

afterEach(() => window.localStorage.clear())

it('names in the address exactly the pages there are', () => {
  expect(ROWS.map((row) => row.id).filter((id) => !isOrgPage(id))).toEqual([])
  for (const id of ['chart', 'look', '', undefined, ['members']]) expect(isOrgPage(id)).toBe(false)
})

describe('the pages under the organization in the main menu', () => {
  it('are the chart, the members, the history, the plugins and the recovery key, in this order', async () => {
    renderApp({ path: '/org', node: everyPage(), enrolled: true })
    await screen.findByRole('link', { name: 'Org chart' })
    await waitFor(() => expect(pagesUnder('Organization')).toEqual(['Org chart', 'Members', 'History', 'Plugins', 'Recovery key']))
  })

  it('have an icon each, and the chart’s is not the one of the entry over them', async () => {
    renderApp({ path: '/org', node: everyPage(), enrolled: true })
    await screen.findByRole('link', { name: 'Org chart' })
    await waitFor(() => expect(pagesUnder('Organization')).toHaveLength(5))
    const iconOf = (link: HTMLElement) => link.querySelector('use')?.getAttribute('href')
    const icons = within(screen.getByRole('list', { name: 'Organization' })).getAllByRole('link').map(iconOf)
    expect(icons[0]).toBe('#i-org-chart')
    expect(new Set([...icons, iconOf(screen.getByRole('link', { name: 'Organization' }))]).size).toBe(6)
  })

  it('say it in Japanese', async () => {
    renderApp({ path: '/org', node: everyPage(), enrolled: true, locale: 'ja' })
    await screen.findByRole('link', { name: '組織図' })
    await waitFor(() => expect(pagesUnder('組織')).toEqual(['組織図', 'メンバー', '変更履歴', 'プラグイン', 'リカバリーキー']))
  })

  it('are the chart alone on a node that offers no other', async () => {
    renderApp({ path: '/org', ...onlyChart(), enrolled: true })
    expect(await screen.findByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page')
    expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
    expect(pagesUnder('Organization')).toEqual(['Org chart'])
  })

  it('are there only while the organization is open', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', node: everyPage(), enrolled: true })
    const entry = await screen.findByRole('link', { name: 'Organization' })
    expect(screen.queryByRole('list', { name: 'Organization' })).not.toBeInTheDocument()
    await user.click(entry)
    expect(await screen.findByRole('list', { name: 'Organization' })).toBeInTheDocument()
  })

  it('open their page at an address of its own, and name it once: the entry above is not the open page itself', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/org', node: everyPage(), enrolled: true })
    await user.click(await screen.findByRole('link', { name: 'Members' }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Members' })).toBeInTheDocument()
    expect(history.location.pathname).toBe('/org')
    expect(history.location.search).toContain('page=members')
    expect(screen.getByRole('link', { name: 'Members' })).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('link', { name: 'Org chart' })).not.toHaveAttribute('aria-current')
    expect(screen.getByRole('link', { name: 'Organization' })).toHaveAttribute('aria-current', 'true')
    await user.click(screen.getByRole('link', { name: 'Org chart' }))
    expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
    expect(history.location.search).toBe('')
  })
})

describe('a page the address names', () => {
  it('begins at the org the address names: it is shown alone, as the pressed chip of the filter', async () => {
    const node = createTestNode({ members: true, moreOrgs: true })
    const labMembers = { ...sampleMembers, org: 'lab' }
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/orgs/lab/members' ? new Response(JSON.stringify(labMembers), { headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/org?page=members&org=lab', node, client, moreOrgs: true, enrolled: true })
    expect(await screen.findByRole('button', { name: 'Lab', pressed: true })).toBeInTheDocument()
  })

  it('is the chart where there is no such page', async () => {
    renderApp({ path: '/org?page=somewhere', node: everyPage(), enrolled: true })
    expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
    expect(await screen.findByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page')
  })

  it('names the requested members page while waiting for access and keeps its contents hidden', async () => {
    const node = everyPage()
    const { client, release } = heldNode(node, ['/api/about'])
    renderApp({ path: '/org?page=members', node, client, enrolled: true })
    await screen.findByRole('link', { name: 'Org chart' })
    expect(screen.getByRole('link', { name: 'Org chart' })).not.toHaveAttribute('aria-current')
    expect(await screen.findByRole('heading', { level: 2, name: 'Members' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Members' })).toHaveAttribute('aria-current', 'page')
    expect(screen.queryByRole('searchbox')).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Tree of units' })).not.toBeInTheDocument()
    release()
    expect(await screen.findByRole('searchbox')).toBeInTheDocument()
  })
})

describe('the name of the open page', () => {
  const openOthers = async (name: string) => within(pagesOf(await pageName(name))).getAllByRole('link', { hidden: true })

  it('is only the heading while the menu shows the pages', async () => {
    renderApp({ path: '/org?page=members', node: everyPage(), enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Members' })
    expect(screen.queryByRole('button', { name: 'Members' })).not.toBeInTheDocument()
  })

  it('opens the other pages with the menu folded, from the chart as from a page', async () => {
    window.localStorage.setItem('agency.menu', 'folded')
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/org', node: everyPage(), enrolled: true })
    await waitFor(async () => expect((await openOthers('Org chart')).map((link) => link.textContent)).toEqual(['Org chart', 'Members', 'History', 'Plugins', 'Recovery key']))
    const [chart, members] = await openOthers('Org chart')
    expect(chart).toHaveAttribute('aria-current', 'page')
    await user.click(members as HTMLElement)
    expect(await screen.findByRole('heading', { level: 2, name: 'Members' })).toBeInTheDocument()
    expect(history.location.search).toContain('page=members')
    expect((await openOthers('Members'))[1]).toHaveAttribute('aria-current', 'page')
  })

  it('closes the list as one of its pages is pressed, also the one on screen', async () => {
    window.localStorage.setItem('agency.menu', 'folded')
    const hide = vi.spyOn(HTMLElement.prototype, 'hidePopover')
    renderApp({ path: '/org?page=members', node: everyPage(), enrolled: true })
    await userEvent.click((await openOthers('Members'))[1] as HTMLElement)
    expect(hide).toHaveBeenCalled()
    hide.mockRestore()
  })

  it('opens them on a phone too, whose bar has no pages, and not over a unit, which is a screen of its own', async () => {
    const restore = phoneWidth()
    try {
      const first = renderApp({ path: '/org', node: everyPage(), enrolled: true })
      await pageName('Org chart')
      expect(screen.queryByRole('list', { name: 'Organization' })).not.toBeInTheDocument()
      first.unmount()
      renderApp({ path: '/org/acme/dev', node: everyPage(), enrolled: true })
      await screen.findByRole('heading', { level: 2, name: 'Development' })
      expect(screen.queryByRole('button', { name: 'Org chart' })).not.toBeInTheDocument()
    } finally {
      restore()
    }
  })

  it('is no button where there is no other page to open', async () => {
    window.localStorage.setItem('agency.menu', 'folded')
    renderApp({ path: '/org', ...onlyChart(), enrolled: true })
    await screen.findByRole('group', { name: 'Tree of units' })
    expect(screen.queryByRole('button', { name: 'Org chart' })).not.toBeInTheDocument()
  })
})
