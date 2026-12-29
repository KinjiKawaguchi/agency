import { act, screen, waitFor, within } from '@testing-library/react'
import listSample from '../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { createApiClient } from '../api/client'
import { heldNode } from '../test/heldNode'
import { currentQueryClient, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isList = (request: Request): boolean => request.method === 'GET' && new URL(request.url, 'http://mock.local').pathname === '/api/conversations'
const complete = { ...listSample, unavailable: [] }
const menu = async (): Promise<HTMLElement> => screen.findByRole('navigation', { name: 'Main menu' })
const talkEntry = (main: HTMLElement): HTMLElement => within(main).getByRole('link', { name: /^Talk/ })
/** The entry with its count, which lies over the link and not in it. */
const talkCell = (main: HTMLElement): HTMLElement => talkEntry(main).parentElement!
const badgeOf = (link: HTMLElement): Element | null => link.parentElement!.querySelector('.nav-count')
// The talk entry has its own reads (the viewer, what the node lists, the list), which the other entries' counts do not wait for.
const talkCountSettled = (main: HTMLElement) => waitFor(() => expect(talkCell(main).querySelector('.skeleton-count')).toBeNull())
const nodeWith = (options: object) => createTestNode({ conversations: true, conversationUnread: true, conversationAnswers: { list: complete }, ...options })

describe('the badge on the talk entry', () => {
  it('shows the sum of the node’s counts and says the real number in the name: 3 and 2 make 5', async () => {
    renderApp({ path: '/desk', node: nodeWith({ unreadCounts: { lead: 3, 'swe-1': 2 } }), enrolled: true })
    const link = await within(await menu()).findByRole('link', { name: 'Talk, 5 new replies' })
    expect(badgeOf(link)?.textContent).toBe('5')
    expect(badgeOf(link)?.getAttribute('aria-hidden')).toBe('true')
  })

  it('reads in Japanese as 「チャット、新しい返信 5 件」', async () => {
    renderApp({ path: '/desk', node: nodeWith({ unreadCounts: { lead: 3, 'swe-1': 2 } }), enrolled: true, locale: 'ja' })
    await within(await screen.findByRole('navigation', { name: 'メインメニュー' })).findByRole('link', { name: 'チャット、新しい返信 5 件' })
  })

  it('shows 99+ above 99 and keeps the real number in the name', async () => {
    renderApp({ path: '/desk', node: nodeWith({ unreadCounts: { lead: 128, 'swe-1': 99, designer: 100 } }), enrolled: true })
    const link = await within(await menu()).findByRole('link', { name: 'Talk, 327 new replies' })
    expect(badgeOf(link)?.textContent).toBe('99+')
  })

  it('shows nothing, and no name, for a count of 0', async () => {
    renderApp({ path: '/desk', node: nodeWith({}), enrolled: true })
    const main = await menu()
    await waitFor(() => expect(main.querySelector('.skeleton-count')).toBeNull())
    expect(talkEntry(main)).not.toHaveAttribute('aria-label')
    expect(badgeOf(talkEntry(main))).toBeNull()
  })

  it('shows a skeleton, never a 0, while the list is read', async () => {
    const node = nodeWith({ unreadCounts: { lead: 3, 'swe-1': 2 } })
    const { client, release } = heldNode(node, ['/api/conversations'])
    renderApp({ path: '/desk', node, client, enrolled: true })
    const main = await menu()
    await waitFor(() => expect(talkCell(main).querySelector('.nav-count.skeleton-count')).not.toBeNull())
    expect(talkEntry(main)).not.toHaveAttribute('aria-label')
    expect(talkCell(main).textContent).not.toMatch(/\d/)
    await act(() => release())
    await within(main).findByRole('link', { name: 'Talk, 5 new replies' })
    expect(talkCell(main).querySelector('.skeleton-count')).toBeNull()
  })

  it('shows the warning mark and no number when a team could not be read, with the agreed sentence in the name', async () => {
    const node = nodeWith({ unreadCounts: { lead: 3, 'swe-1': 2 }, conversationAnswers: { list: listSample } })
    renderApp({ path: '/desk', node, client: createApiClient((request) => node.handle(request)), enrolled: true })
    const link = await within(await menu()).findByRole('link', { name: 'Talk, The number of new replies cannot be read yet.' })
    expect(badgeOf(link)?.classList.contains('nav-unreadable')).toBe(true)
    expect(badgeOf(link)?.textContent).toBe('')
  })

  it('says 「チャット、新しい返信の数は、まだ読めません。」 in Japanese', async () => {
    const node = nodeWith({ conversationAnswers: { list: listSample } })
    renderApp({ path: '/desk', node, enrolled: true, locale: 'ja' })
    await within(await screen.findByRole('navigation', { name: 'メインメニュー' })).findByRole('link', { name: 'チャット、新しい返信の数は、まだ読めません。' })
  })

  it('shows no badge at all on a node that keeps no read marks, although the list is there', async () => {
    renderApp({ path: '/desk', node: createTestNode({ conversations: true, conversationAnswers: { list: complete } }), enrolled: true })
    const main = await menu()
    await talkCountSettled(main)
    expect(talkCell(main).querySelector('.nav-count')).toBeNull()
    expect(talkEntry(main)).not.toHaveAttribute('aria-label')
  })

  it('shows no badge on a node that has no conversations', async () => {
    renderApp({ path: '/desk', enrolled: true })
    const main = await menu()
    await talkCountSettled(main)
    expect(talkCell(main).querySelector('.nav-count')).toBeNull()
  })

  it('counts a reply that comes after, and counts none of a message the owner wrote', async () => {
    let unread = { lead: 0, 'swe-1': 0, designer: 0 }
    const node = nodeWith({})
    const client = createApiClient(async (request) => {
      if (!isList(request)) return node.handle(request)
      const given = (await (await node.handle(request)).json()) as { agents: Array<{ talkWith: keyof typeof unread }> }
      // The owner's own message in a conversation is not a reply: the node's number for it stays 0.
      return json({ ...given, agents: given.agents.map((one) => ({ ...one, unread: unread[one.talkWith] })) })
    })
    renderApp({ path: '/desk', node, client, enrolled: true })
    const main = await menu()
    await waitFor(() => expect(main.querySelector('.skeleton-count')).toBeNull())
    expect(badgeOf(talkEntry(main))).toBeNull()
    unread = { ...unread, lead: 1 }
    await act(() => currentQueryClient().invalidateQueries({ queryKey: ['conversations'] }))
    await within(main).findByRole('link', { name: 'Talk, 1 new reply' })
    unread = { ...unread, lead: 2 }
    await act(() => currentQueryClient().invalidateQueries({ queryKey: ['conversations'] }))
    await within(main).findByRole('link', { name: 'Talk, 2 new replies' })
  })

  it('goes down once the conversation is opened, by the node’s answer to the read mark', async () => {
    renderApp({ path: '/talk/acme/app/lead', node: nodeWith({ unreadCounts: { lead: 1 } }), enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    const main = await menu()
    await waitFor(() => expect(talkEntry(main)).not.toHaveAttribute('aria-label'))
    expect(badgeOf(talkEntry(main))).toBeNull()
  })

  it('is in the bar on a phone as well, with the same name', async () => {
    Object.defineProperty(window, 'matchMedia', {
      value: (query: string) => ({ matches: query === '(max-width: 719px)', media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
      configurable: true,
    })
    try {
      renderApp({ path: '/desk', node: nodeWith({ unreadCounts: { lead: 3, 'swe-1': 2 } }), enrolled: true })
      const link = await within(await menu()).findByRole('link', { name: 'Talk, 5 new replies' })
      expect(badgeOf(link)?.textContent).toBe('5')
    } finally {
      Reflect.deleteProperty(window, 'matchMedia')
    }
  })
})
