import { screen, waitFor } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { phoneWidth } from '../test/phoneWidth'
import { currentQueryClient, refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

/** The app on a page without the claims, and every path it asks for. */
function open(options: Parameters<typeof createTestNode>[0], stand: (path: string) => Response | undefined = () => undefined, locale: 'en' | 'ja' = 'en') {
  const node = createTestNode(options)
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    asked.push(path)
    return stand(path) ?? node.handle(request)
  })
  renderApp({ path: '/settings', node, client, enrolled: true, locale })
  return { asked }
}
const isStill = () => waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))

describe('the number of those who wait to join, on the entry of the organization', () => {
  it.each([
    ['en', 'Organization, 1 waiting to join'],
    ['ja', '組織, 参加の承認待ち 1 件'],
  ] as const)('is there on every page, and its name says it aloud (%s)', async (locale, name) => {
    open({ members: true, claims: 'waiting' }, undefined, locale)
    const entry = await screen.findByRole('link', { name })
    expect(entry.parentElement?.querySelector('.nav-count')).toHaveTextContent('1')
  })

  it('is there on a phone too', async () => {
    const giveBack = phoneWidth()
    open({ members: true, claims: 'waiting' })
    expect(await screen.findByRole('link', { name: 'Organization, 1 waiting to join' })).toBeInTheDocument()
    giveBack()
  })

  it('is no number while nobody waits', async () => {
    open({ members: true, claims: 'none' })
    const entry = await screen.findByRole('link', { name: 'Organization' })
    await waitFor(() => expect(currentQueryClient().getQueryData(['claims'])).toBeDefined())
    await waitFor(() => expect(entry.parentElement?.querySelector('.nav-count')).toBeNull())
  })

  it('is said not to be readable when it cannot be read, and comes once it can', async () => {
    let isDown = true
    open({ members: true, claims: 'waiting' }, (path) => (path === '/api/claims' && isDown ? Response.json({ error: 'down' }, { status: 500 }) : undefined))
    const entry = await screen.findByRole('link', { name: 'Organization, The people waiting to join cannot be read yet.' }, { timeout: 5_000 })
    expect(entry.parentElement?.querySelector('.nav-unreadable')).not.toBeNull()
    isDown = false
    await refreshQueries(['claims'])
    expect(await screen.findByRole('link', { name: 'Organization, 1 waiting to join' })).toBeInTheDocument()
  }, 15_000)

  it('is read with one call, without the people of any org', async () => {
    const { asked } = open({ members: true, claims: 'waiting', moreOrgs: true })
    await screen.findByRole('link', { name: 'Organization, 1 waiting to join' })
    await isStill()
    expect(asked.filter((path) => path === '/api/claims')).toHaveLength(1)
    expect(asked.filter((path) => path.endsWith('/members'))).toEqual([])
  })

  it.each([
    ['a member the node hosts', { members: true, claims: 'waiting', guest: { member: 'carol', label: 'Carol' } }, undefined],
    ['the owner of a node that has no such list', {}, undefined],
    ['somebody whose orgs have their root key elsewhere', { members: true, claims: 'waiting' }, false],
  ] as const)('is not asked for by %s', async (_who, options, isRoot) => {
    const me = isRoot === undefined ? undefined : ((await (await createTestNode(options).handle(new Request('http://mock.local/api/me'))).json()) as { orgs: object[] })
    const { asked } = open(options, (path) => (path === '/api/me' && me !== undefined ? Response.json({ ...me, orgs: me.orgs.map((org) => ({ ...org, isRoot })) }) : undefined))
    await screen.findByRole('navigation', { name: 'Main menu' })
    await new Promise((resolve) => setTimeout(resolve, 400))
    await isStill()
    // The part that says there is nothing to count comes in a file of its own.
    await waitFor(() => expect(document.querySelector('.skeleton-count')).toBeNull())
    expect(asked).not.toContain('/api/claims')
  })
})
