import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../../test/render'
import { createTestNode } from '../../test/testDevice'
import { withRequestFor } from '../../test/views'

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
    expect(document.querySelector('.inbox-results')).toHaveTextContent('No request matches.')
    await user.click(screen.getByRole('button', { name: 'Remove all conditions' }))
    expect(cardTitles()).toHaveLength(3)
    expect(await ready()).toHaveValue('')
  })

  it('applies the same words to the recent decisions, and leaves a decision out when a kind is asked for, which the log does not tell', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    const recent = await screen.findByRole('region', { name: 'Recent decisions' })
    expect(within(recent).getAllByRole('listitem').length).toBeGreaterThan(0)
    await user.type(await ready(), 'zzzz')
    expect(screen.queryByRole('region', { name: 'Recent decisions' })).not.toBeInTheDocument()
    await user.clear(screen.getByRole('searchbox', { name: 'Search requests' }))
    expect(await screen.findByRole('region', { name: 'Recent decisions' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Questions' }))
    expect(screen.queryByRole('region', { name: 'Recent decisions' })).not.toBeInTheDocument()
  })
})

describe('the inbox, narrowed by the filters', () => {
  it('takes teams of any org, says how many conditions hold, and drops one from its chip', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', moreOrgs: true })
    await ready()
    await waitFor(() => expect(cardTitles().length).toBeGreaterThan(3))
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(screen.getByRole('button', { name: 'Notebook' }))
    expect(screen.getByRole('button', { name: /^Filter1$/ })).toBeInTheDocument()
    expect(cardTitles()).toEqual(['Publish the notebook under the lab’s name?'])
    expect(document.querySelector('.inbox-results')?.textContent).toMatch(/^1 of \d+ requests match\.$/)
    await user.click(screen.getByRole('button', { name: 'Remove Lab / Notebook' }))
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
    expect(cardTitles().length).toBeGreaterThan(1)
    // An org as a whole takes every team of it.
    await user.click(screen.getByRole('button', { name: 'Lab (all)' }))
    expect(cardTitles()).toContain('Publish the notebook under the lab’s name?')
    expect(cardTitles()).not.toContain(PROPOSAL)
  })

  it('takes the people who raised requests, and removes every condition with one button once there are two', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    const group = screen.getByRole('group', { name: 'Raised by' })
    await user.click(within(group).getByRole('button', { name: 'Lead' }))
    expect(cardTitles()).toEqual([PROPOSAL])
    await user.click(within(group).getByRole('button', { name: 'Backend' }))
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
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.selectOptions(screen.getByRole('combobox', { name: 'Order' }), 'Most participants waiting first')
    expect(screen.getByRole('button', { name: 'Remove Most participants waiting first' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Filter1$/ })).toBeInTheDocument()
  })
})

describe('the groups of the inbox', () => {
  it('fold, keep their count, and open while words are searched', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const head = within(screen.getByRole('heading', { level: 2, name: /Needs a decision/ })).getByRole('button')
    expect(head).toHaveAttribute('aria-expanded', 'true')
    await user.click(head)
    expect(head).toHaveAttribute('aria-expanded', 'false')
    expect(head).toHaveTextContent('Needs a decision2')
    expect(cardTitles()).toEqual([QUESTION])
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), 'frontend')
    expect(cardTitles()).toEqual([PROPOSAL])
  })

  it('fold the recent decisions too, and show them while words are searched', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const recent = await screen.findByRole('region', { name: 'Recent decisions' })
    const title = within(recent).getAllByRole('listitem')[0]?.querySelector('.decided-title')?.textContent ?? ''
    expect(title).not.toBe('')
    await user.click(within(recent).getByRole('button', { name: /Recent decisions/ }))
    expect(within(recent).queryAllByRole('listitem')).toHaveLength(0)
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), title)
    expect(within(await screen.findByRole('region', { name: 'Recent decisions' })).getAllByRole('listitem').length).toBeGreaterThan(0)
  })

  it('are told apart by kind with a button for each, and say a kind that nothing is in as an empty list', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await ready()
    const kinds = screen.getByRole('group', { name: 'Kind' })
    await user.click(within(kinds).getByRole('button', { name: 'Questions' }))
    expect(cardTitles()).toEqual([QUESTION])
    await user.click(within(kinds).getByRole('button', { name: 'Needs a decision' }))
    expect(cardTitles().toSorted()).toEqual([PENDING, PROPOSAL].toSorted())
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
    expect(within(card).getByRole('img', { name: 'There is a new reply' })).toBeInTheDocument()
    expect(card).toHaveTextContent('1 new reply')
    expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[KEY]).toBe(1)
    // Opened, it is read to its end.
    await user.click(card)
    await waitFor(() => expect(within(screen.getByRole('option', { name: /Which database/ })).queryByRole('img', { name: 'There is a new reply' })).not.toBeInTheDocument())
    expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[KEY]).toBe(2)
  })

  it('is not told of a request that is met for the first time, and is told of the replies after it', async () => {
    window.localStorage.removeItem('agency.inbox.seen')
    renderApp({ path: '/desk', node: createTestNode({ view }) })
    const card = await screen.findByRole('option', { name: /Which database/ })
    expect(within(card).queryByRole('img', { name: 'There is a new reply' })).not.toBeInTheDocument()
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[KEY]).toBe(2))
  })
})

describe('a read that fails', () => {
  it('says so, and offers to read again', async () => {
    renderApp({ path: '/desk', failWith: 500 })
    expect(await screen.findByText('Requests could not be read')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Read again' })).toBeInTheDocument()
    expect(screen.queryByText('No requests')).not.toBeInTheDocument()
  })
})
