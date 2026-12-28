import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { handled, openMenu } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { withRequestFor } from '@/test/views'
import { warmInbox } from '@/test/warmPages'
import { filterTree, sortChoice } from './narrow/menus'

beforeAll(() => Promise.all([warmInbox(), filterTree.load(), sortChoice.load()]))

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

const cards = () => screen.queryAllByRole('option').filter((one) => one.tagName === 'BUTTON')
const cardTitles = () => cards().map((card) => card.querySelector('.inbox-title')?.textContent)
/** The search box that takes words: the one of the placeholder shape, which is disabled, is gone once the cards are there. */
const ready = async () => {
  await waitFor(() => expect(cards().length).toBeGreaterThan(0))
  return screen.getByRole('searchbox', { name: 'Search requests' })
}

describe('the inbox, narrowed by words', () => {
  it('shows what matches, marks the words, says how many of all match, and has a chip to remove them', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await user.type(await ready(), 'database')
    expect(cardTitles()).toEqual([QUESTION])
    expect(document.querySelector('.inbox-title mark')?.textContent).toBe('database')
    expect(document.querySelector('.inbox-results')).toHaveTextContent('1 of 3 requests match.')
    expect(document.querySelector('.inbox-results')).not.toHaveClass('sr-only')
    await user.click(screen.getByRole('button', { name: 'Remove “database”' }))
    expect(cardTitles()).toHaveLength(3)
    expect(screen.queryByText(/requests match/)).not.toBeInTheDocument()
  })

  it('finds a word that is in a post of the thread, and shows the stretch around it on the card', async () => {
    const view = { ...withRequestFor('owner'), requests: withRequestFor('owner').requests.map((request) => (request.title === PROPOSAL ? { ...request, thread: [{ from: 'lead', text: 'The migration window is on Saturday', at: '2026-11-24T12:00:00Z' }] } : request)) }
    const user = userEvent.setup()
    renderApp({ path: '/desk', node: createTestNode({ view }) })
    await user.type(await ready(), 'saturday')
    expect(cardTitles()).toEqual([PROPOSAL])
    expect(document.querySelector('.inbox-hit')).toHaveTextContent('Lead: … window is on Saturday')
    expect(document.querySelector('.inbox-hit mark')?.textContent).toBe('Saturday')
  })

  it('says why the list is empty, and has a button that takes every condition off, when nothing matches', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await user.type(await ready(), 'zzzz')
    expect(await screen.findByText('No request matches')).toBeInTheDocument()
    expect(screen.getByText('Change the words or the filters, or remove them.')).toBeInTheDocument()
    // The heading of the empty list says it on the screen; the status line says it to a screen reader only, so it is not seen twice.
    expect(document.querySelector('.inbox-results')).toHaveTextContent('No request matches.')
    expect(document.querySelector('.inbox-results')).toHaveAttribute('role', 'status')
    expect(document.querySelector('.inbox-results')).toHaveClass('sr-only')
    await user.click(screen.getByRole('button', { name: 'Remove all conditions' }))
    expect(cardTitles()).toHaveLength(3)
    expect(screen.getByRole('searchbox', { name: 'Search requests' })).toHaveValue('')
  })

  it('applies the same words to the recent decisions, and keeps in sight the one that did not get through, whatever narrows the list', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    const recent = await handled()
    const all = within(recent).getAllByRole('listitem').length
    expect(all).toBeGreaterThan(2)
    const kept = () => within(screen.getByRole('region', { name: 'Handled' })).getAllByRole('listitem')
    await user.type(await ready(), 'zzzz')
    expect(kept().length).toBeLessThan(all)
    for (const row of kept()) expect(row).toHaveTextContent('Could not be sent')
    await user.clear(screen.getByRole('searchbox', { name: 'Search requests' }))
    await waitFor(() => expect(kept()).toHaveLength(all))
    // The log does not say which kind a request was: a kind asked for leaves the decisions that went through out.
    await user.click(within(screen.getByRole('group', { name: 'Kind' })).getByRole('button', { name: 'Needs a reply' }))
    expect(kept().length).toBeLessThan(all)
    for (const row of kept()) expect(row).toHaveTextContent('Could not be sent')
  })

  it('says why a request is in the results when the word is in the first explanation, an option or the document, and marks whoever raised it', async () => {
    const view = {
      ...withRequestFor('owner'),
      requests: withRequestFor('owner').requests.map((request) => (request.title === PROPOSAL ? { ...request, context: 'First line.\nThe second line mentions zebras.', options: [{ key: 'a', text: 'Approve now', isRecommended: false, detail: 'with a quagga on top' }, { key: 'b', text: 'Reject', isRecommended: false }] } : request)),
    }
    const user = userEvent.setup()
    renderApp({ path: '/desk', node: createTestNode({ view }) })
    await user.type(await ready(), 'zebras')
    expect(document.querySelector('.inbox-hit')).toHaveTextContent('First explanation: …line mentions zebras.')
    await user.clear(screen.getByRole('searchbox', { name: 'Search requests' }))
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), 'quagga')
    expect(document.querySelector('.inbox-hit')).toHaveTextContent('Option: with a quagga on top')
    await user.clear(screen.getByRole('searchbox', { name: 'Search requests' }))
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), 'lead')
    expect(cardTitles()).toContain(PROPOSAL)
    expect(document.querySelector('.inbox-sub mark')?.textContent).toBe('Lead')
    expect(document.querySelector('.inbox-hit')).toBeNull()
  })
})

describe('the inbox, narrowed by the filters', () => {
  it('takes teams of any org, says how many conditions hold, and drops one from its chip', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', moreOrgs: true })
    await ready()
    await waitFor(() => expect(cardTitles().length).toBeGreaterThan(3))
    await user.click(openMenu('Filter').getByRole('checkbox', { name: 'Notebook' }))
    // The filter is an icon: it has a dot while a condition holds, and it says how many in its name, since a dot is not read.
    const narrowed = screen.getByRole('button', { name: 'Filter (1)' })
    expect(narrowed).toHaveClass('is-on')
    expect(narrowed).toHaveAttribute('title', 'Filter (1)')
    expect(narrowed).toHaveTextContent('')
    expect(cardTitles()).toEqual(['Publish the notebook under the lab’s name?'])
    // A team that could not be read leaves the whole unknown: the count is of what was read.
    expect(document.querySelector('.inbox-results')?.textContent).toBe('1 request matches.')
    await user.click(screen.getByRole('button', { name: 'Remove Lab / Notebook' }))
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filter' })).not.toHaveClass('is-on')
    expect(screen.queryByRole('button', { name: /^Filter \(/ })).not.toBeInTheDocument()
    expect(cardTitles().length).toBeGreaterThan(1)
    // An org as a whole takes every team of it.
    await user.click(openMenu('Filter').getByRole('checkbox', { name: 'Lab' }))
    expect(cardTitles()).toContain('Publish the notebook under the lab’s name?')
    expect(cardTitles()).not.toContain(PROPOSAL)
  })

  it('takes the people who raised requests, and removes every condition with one button once there are two', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const tree = openMenu('Filter')
    await user.click(tree.getByRole('checkbox', { name: 'Lead' }))
    expect(cardTitles()).toEqual([PROPOSAL])
    await user.click(tree.getByRole('checkbox', { name: 'Backend' }))
    expect(screen.getByRole('button', { name: 'Filter (2)' })).toHaveClass('is-on')
    expect(cardTitles().toSorted()).toEqual([PROPOSAL, QUESTION].toSorted())
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), 'database')
    expect(cardTitles()).toEqual([QUESTION])
    await user.click(screen.getByRole('button', { name: 'Remove all' }))
    expect(cardTitles()).toHaveLength(3)
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
  })

  it('lists the ones that stop the most members first when asked, and the newest post first otherwise', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const orders = openMenu('Sort')
    expect(orders.getAllByRole('radio').map((one) => one.closest('label')?.textContent)).toEqual(['Newest post first', 'Most participants waiting first'])
    expect(screen.getByRole('button', { name: 'Sort' })).not.toHaveClass('is-on')
    await user.click(orders.getByRole('radio', { name: 'Most participants waiting first' }))
    // The button says the order, and no chip does: the order takes nothing out of the list.
    expect(screen.getByRole('button', { name: 'Sort: Most participants waiting first' })).toHaveClass('is-on')
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filter' })).not.toHaveClass('is-on')
  })
})

describe('the groups of the inbox', () => {
  it('fold, keep their count, and open while words are searched', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const head = within(screen.getByRole('heading', { level: 2, name: /Needs a reply/ })).getByRole('button')
    expect(head).toHaveAttribute('aria-expanded', 'true')
    await user.click(head)
    expect(head).toHaveAttribute('aria-expanded', 'false')
    expect(head).toHaveTextContent('Needs a reply3')
    expect(cardTitles()).toEqual([])
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), 'frontend')
    expect(cardTitles()).toEqual([PROPOSAL])
  })

  it('have what was handled folded as given with its count, and show it while words are searched', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const group = await screen.findByRole('region', { name: 'Handled' })
    const head = within(group).getByRole('button', { name: /Handled/ })
    expect(head).toHaveAttribute('aria-expanded', 'false')
    expect(head.querySelector('.count')?.textContent).toMatch(/^[1-9]/)
    expect(within(group).queryAllByRole('listitem')).toHaveLength(0)
    await user.click(head)
    const title = within(group).getAllByRole('listitem')[0]?.querySelector('.decided-title')?.textContent ?? ''
    expect(title).not.toBe('')
    await user.click(head)
    expect(within(group).queryAllByRole('listitem')).toHaveLength(0)
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), title)
    expect(within(await screen.findByRole('region', { name: 'Handled' })).getAllByRole('listitem').length).toBeGreaterThan(0)
  })

  it('list a question and a decision as one kind, with options or without, beside the signatures, and say a kind that nothing is in as an empty list', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const kinds = screen.getByRole('group', { name: 'Kind' })
    expect(within(kinds).getAllByRole('button').map((button) => button.textContent)).toEqual(['All', 'Needs a reply', 'Needs a signature'])
    await user.click(within(kinds).getByRole('button', { name: 'Needs a reply' }))
    expect(cardTitles().toSorted()).toEqual([PENDING, PROPOSAL, QUESTION].toSorted())
    await user.click(within(kinds).getByRole('button', { name: 'Needs a signature' }))
    expect(await screen.findByText('No request matches')).toBeInTheDocument()
  })
})

describe('a new reply', () => {
  const view = { ...withRequestFor('owner'), requests: withRequestFor('owner').requests.map((request) => (request.title === QUESTION ? { ...request, thread: [{ from: 'lead', text: 'First', at: '2026-11-24T12:00:00Z' }, { from: 'lead', text: 'Second', at: '2026-11-24T12:30:00Z' }] } : request)) }
  const KEY = 'acme:app:r-20261124-110000-a1b2'

  it('is marked on the card, with how many there are, until the request is opened', async () => {
    window.localStorage.setItem('agency.inbox.seen', JSON.stringify({ [KEY]: 1 }))
    const user = userEvent.setup()
    renderApp({ path: '/desk', node: createTestNode({ view }) })
    const card = await screen.findByRole('option', { name: /Which database/ })
    expect(card.querySelector('.inbox-new-dot')).not.toBeNull()
    expect(card).toHaveTextContent('1 new reply')
    expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[KEY]).toBe(1)
    // Opened, it is read to its end.
    await user.click(card)
    await waitFor(() => expect(screen.getByRole('option', { name: /Which database/ }).querySelector('.inbox-new-dot')).toBeNull())
    expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[KEY]).toBe(2)
  })

  it('is not told of a request that is met for the first time, and is told of the replies after it', async () => {
    window.localStorage.removeItem('agency.inbox.seen')
    renderApp({ path: '/desk', node: createTestNode({ view }) })
    const card = await screen.findByRole('option', { name: /Which database/ })
    expect(card.querySelector('.inbox-new-dot')).toBeNull()
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[KEY]).toBe(2))
  })
})

describe('a read that fails', () => {
  it('says so, and offers to read again', async () => {
    renderApp({ path: '/desk', failWith: 500 })
    expect(await screen.findByText('Requests could not be read')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Read again' })).toBeInTheDocument()
    expect(screen.queryByText('No request needs your reply.')).not.toBeInTheDocument()
  })
})
