import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { renderApp } from '@/test/render'
import type { OnDemand } from '@/shared/lib/loading'
import { fetchInbox } from './index'
import { PROPOSAL_OPEN } from '@/test/views'

// How often files are asked for again by themselves is in askAgain.test.ts: here each load is one try.
vi.mock('@/shared/lib/loading/askAgain', () => ({ askAgain: (load: () => Promise<unknown>) => load() }))

// The files of the controls over the list (the search, the kinds, the filter and the order) come, or do not, when the test says so, and so does the browser's idle time.
type Parts = typeof import('./ui/list/controls/InboxControls')
const held = vi.hoisted(() => ({ source: undefined as unknown, loads: [] as Array<{ arrive: () => void; fail: () => void }>, idle: new Map<number, () => void>() }))
const source = () => held.source as OnDemand<Parts>
vi.mock('./ui/list/controls/controls', () => ({ controls: { now: () => source().now(), load: () => source().load() } }))

// The files of an open request are fetched ahead in idle time too, which is in useRequestAhead.test.tsx: here only those of the controls wait for it.
vi.mock('./ui/request/useRequestAhead', () => ({ useRequestAhead: () => undefined }))
// So is the frame of the notices, which is in noticesAsked.test.tsx.
vi.mock('./ui/list/notices/InboxNotices', () => ({ InboxNotices: () => null }))

let parts: Parts
beforeAll(async () => {
  await fetchInbox()
  parts = await import('./ui/list/controls/InboxControls')
})

beforeEach(async () => {
  const { onDemand } = await import('@/shared/lib/loading')
  held.loads = []
  held.idle.clear()
  let asked = 0
  vi.stubGlobal('requestIdleCallback', (work: () => void) => {
    asked += 1
    held.idle.set(asked, work)
    return asked
  })
  vi.stubGlobal('cancelIdleCallback', (id: number) => held.idle.delete(id))
  held.source = onDemand(() => new Promise<Parts>((resolve, reject) => held.loads.push({ arrive: () => resolve(parts), fail: () => reject(new TypeError('not loaded')) })))
})
afterEach(() => {
  // The list calls off what it waits for as it goes, so it goes first.
  cleanup()
  vi.unstubAllGlobals()
})

const end = (index: number, how: 'arrive' | 'fail') =>
  act(async () => {
    held.loads[index]?.[how]()
    await new Promise((resolve) => setTimeout(resolve))
  })

/** The list has been painted, and the browser is idle: the files are asked for. */
const idle = async () => {
  await waitFor(() => expect(held.idle.size).toBe(1))
  expect(held.loads).toHaveLength(0)
  act(() => held.idle.forEach((work) => work()))
  expect(held.loads).toHaveLength(1)
}

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const OF_LAB = 'Publish the notebook under the lab’s name?'
const row = (title: string) => screen.findByRole('option', { name: new RegExp(title.replace('?', '\\?')) })
const search = () => screen.queryByRole('searchbox', { name: 'Search requests' })
const inbox = () => screen.getByRole('region', { name: 'Inbox' })
const keepLab = () => window.localStorage.setItem('agency.orgs.chosen.alice.inbox', '["lab"]')

describe('the list while its controls are not here yet', () => {
  it('has its requests, which open, and the controls as shapes that cannot be pressed', async () => {
    renderApp({ path: '/desk' })
    fireEvent.click(await row(QUESTION))
    expect(await screen.findByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    for (const name of ['Filter', 'Sort']) expect(within(inbox()).getByRole('button', { name })).toBeDisabled()
    expect(search()).toBeNull()
    expect(inbox().querySelector('.inbox-search-shape')).not.toBeNull()
    await idle()
    await end(0, 'arrive')
    for (const name of ['Filter', 'Sort']) expect(within(inbox()).getByRole('button', { name })).toBeEnabled()
    expect(search()).toBeInTheDocument()
    expect(inbox().querySelector('.inbox-search-shape')).toBeNull()
  })

  it('is narrowed by an org that was kept from its first draw, with what is in force said, and neither changes when the controls come', async () => {
    keepLab()
    const drawn: string[] = []
    const watch = new MutationObserver(() => void drawn.push(...screen.queryAllByRole('option').map((one) => one.textContent ?? '')))
    watch.observe(document.body, { childList: true, subtree: true })
    renderApp({ path: '/desk', moreOrgs: true })
    await row(OF_LAB)
    const chip = screen.getByRole('button', { name: 'Remove Lab' })
    expect(within(screen.getByRole('group', { name: 'Conditions applied' })).getByRole('status')).toHaveTextContent('match')
    expect(search()).toBeNull()
    await idle()
    await end(0, 'arrive')
    watch.disconnect()
    expect(search()).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Remove Lab' })).toBe(chip)
    expect(drawn.some((one) => one.includes(OF_LAB))).toBe(true)
    expect(drawn.filter((one) => one.includes(PROPOSAL))).toEqual([])
  })

  it('can have the kept org taken off before they come', async () => {
    keepLab()
    renderApp({ path: '/desk', moreOrgs: true })
    await row(OF_LAB)
    fireEvent.click(screen.getByRole('button', { name: 'Remove Lab' }))
    expect(await row(PROPOSAL)).toBeInTheDocument()
    expect(search()).toBeNull()
  })
})

describe('the controls, when they come', () => {
  it('take nothing from the list: the open request, the focus and the place it was scrolled to stay', async () => {
    renderApp({ path: '/desk' })
    const chosen = await row(QUESTION)
    fireEvent.click(chosen)
    act(() => chosen.focus())
    const pile = chosen.closest('.desk-pile') as HTMLElement
    pile.scrollTop = 40
    expect(held.loads).toHaveLength(1)
    await end(0, 'arrive')
    expect(search()).toBeInTheDocument()
    expect(await row(QUESTION)).toBe(chosen)
    expect(chosen).toHaveAttribute('aria-selected', 'true')
    expect(chosen).toHaveFocus()
    expect(chosen.closest('.desk-pile')).toBe(pile)
    expect(pile.scrollTop).toBe(40)
  })

  it('stand in the order the keyboard goes through: the search, the kinds, the filter, the order, what is in force, the list', async () => {
    keepLab()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    await row(OF_LAB)
    await idle()
    await end(0, 'arrive')
    const stops = [...inbox().querySelectorAll<HTMLElement>('button, input')].filter((one) => one.closest('[popover]') === null)
    const names = stops.map((one) => one.getAttribute('aria-label') ?? one.textContent)
    expect(names.slice(0, 7)).toEqual(['Search requests', 'All', 'Needs a reply', 'Needs a signature', expect.stringMatching(/^Filter/), 'Sort', 'Remove Lab'])
    expect(stops.findIndex((one) => one.getAttribute('role') === 'option')).toBeGreaterThan(6)
  })

  it('put the way to go one by one in the heading, before all of them, and the two menus in the row of the kinds, which held their places', async () => {
    renderApp({ path: '/desk' })
    await row(QUESTION)
    const heading = () => within(inbox().querySelector('header') as HTMLElement).queryAllByRole('button').map((one) => [one.textContent, one.title])
    const inRow = () => within(inbox().querySelector('.inbox-tools') as HTMLElement).getAllByRole('button').map((one) => one.getAttribute('aria-label') ?? one.textContent)
    expect(heading()).toEqual([])
    expect(inRow()).toEqual(['Filter', 'Sort'])
    await idle()
    await end(0, 'arrive')
    expect(heading()).toEqual([['One by one', 'One by one']])
    expect(inRow()).toEqual(['All', 'Needs a reply', 'Needs a signature', 'Filter', 'Sort'])
    const start = within(inbox()).getByRole('button', { name: 'One by one' })
    expect(start.compareDocumentPosition(search() as HTMLElement)).toBe(Node.DOCUMENT_POSITION_FOLLOWING)
  })

  it('are there from the first draw where their files already are', async () => {
    await Promise.all([source().load(), end(0, 'arrive')])
    renderApp({ path: '/desk' })
    await row(QUESTION)
    expect(search()).toBeInTheDocument()
    expect(held.loads).toHaveLength(1)
  })
})

describe('the files of the controls', () => {
  it('are asked for at once when a pointer comes to their place, and not again when the browser is idle', async () => {
    renderApp({ path: '/desk' })
    await row(QUESTION)
    expect(held.loads).toHaveLength(0)
    fireEvent.pointerEnter(inbox().querySelector('.inbox-top') as HTMLElement)
    expect(held.loads).toHaveLength(1)
    await waitFor(() => expect(held.idle.size).toBe(1))
    act(() => held.idle.forEach((work) => work()))
    expect(held.loads).toHaveLength(1)
  })

  it('are asked for at once when the focus comes to their place', async () => {
    renderApp({ path: PROPOSAL_OPEN })
    const request = await row(QUESTION)
    expect(held.loads).toHaveLength(0)
    act(() => request.focus())
    expect(held.loads).toHaveLength(1)
  })

  it('are not asked for once the list is left', async () => {
    const { unmount } = renderApp({ path: '/desk' })
    await row(QUESTION)
    await waitFor(() => expect(held.idle.size).toBe(1))
    unmount()
    expect(held.idle.size).toBe(0)
    expect(held.loads).toHaveLength(0)
  })

  it('that did not come wait for the press: neither a pointer nor the idle time asks for them again', async () => {
    renderApp({ path: '/desk' })
    await row(QUESTION)
    await idle()
    await end(0, 'fail')
    fireEvent.pointerEnter(inbox().querySelector('.inbox-top') as HTMLElement)
    expect(held.loads).toHaveLength(1)
    expect(held.idle.size).toBe(0)
  })
})

describe('controls whose files do not come', () => {
  it('are said in the place of the search, with the list as usable as before, and come at another try', async () => {
    renderApp({ path: '/desk' })
    await row(QUESTION)
    await idle()
    await end(0, 'fail')
    const failure = within(inbox()).getByRole('alert')
    expect(failure).toHaveTextContent('This part could not be loaded.')
    fireEvent.click(await row(PROPOSAL))
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    fireEvent.click(await row(QUESTION))
    expect(await screen.findByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    fireEvent.click(within(failure).getByRole('button', { name: 'Load again' }))
    expect(held.loads).toHaveLength(2)
    await end(1, 'arrive')
    expect(search()).toBeInTheDocument()
    expect(within(inbox()).queryByRole('alert')).toBeNull()
  })

  it('are offered with a reload after a second time', async () => {
    renderApp({ path: '/desk' })
    await row(QUESTION)
    await idle()
    await end(0, 'fail')
    fireEvent.click(screen.getByRole('button', { name: 'Load again' }))
    await end(1, 'fail')
    expect(within(within(inbox()).getByRole('alert')).getByRole('button', { name: 'Reload' })).toBeInTheDocument()
    expect(await row(QUESTION)).toBeInTheDocument()
  })
})
