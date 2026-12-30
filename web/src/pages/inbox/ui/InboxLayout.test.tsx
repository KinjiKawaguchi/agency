import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView } from '@/api/teamview'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

/** A browser whose window is as wide as the queries asked for say. */
function stubMatchMedia(matching: readonly string[]): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: matching.includes(query), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

afterEach(() => {
  Reflect.deleteProperty(window, 'matchMedia')
})

describe('the inbox on a phone', () => {
  it('has no card selected in the list, and a reply that was not read stays marked: nothing is open in it', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    const key = 'acme:app:r-20261124-113000-c3d4'
    window.localStorage.setItem('agency.inbox.seen', JSON.stringify({ [key]: 0 }))
    const view = { ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? { ...request, thread: [{ from: 'lead', text: 'A reply', at: '2026-11-24T12:00:00Z' }] } : request)) }
    renderApp({ path: '/desk', node: createTestNode({ view }) })
    const card = await screen.findByRole('option', { name: new RegExp(PROPOSAL) })
    expect(card).toHaveAttribute('aria-selected', 'false')
    expect(card.querySelector('.inbox-replied')).toHaveTextContent('New reply')
    expect(card.querySelector('.inbox-new-dot')).toBeNull()
    expect(document.querySelector('article.inbox-item')).toBeNull()
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[key]).toBe(0)
    await userEvent.setup().click(card)
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[key]).toBe(1))
  })

  it('has a way back to the list from a link to a request that is not there, and does not open another', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    renderApp({ path: '/desk?item=acme%3Aapp%3Ar-gone' })
    expect(await screen.findByText('This request is not in the inbox', { selector: '.framed-notice strong' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: PROPOSAL })).toBeNull()
    await userEvent.setup().click(screen.getByRole('button', { name: /Inbox$/ }))
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(screen.queryByText(/is not in the inbox/)).toBeNull()
  })

  it('keeps the phone on the open request after deciding, with a way back to the list', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    const user = userEvent.setup()
    renderApp({ path: '/desk', enrolled: true })
    const desk = await waitFor(() => {
      const found = document.querySelector('.desk')
      if (found === null) throw new Error('no desk')
      return found
    })
    expect(desk).toHaveAttribute('data-screen', 'list')
    await user.click(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }))
    await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'detail'))
    await user.click(screen.getByRole('button', { name: 'Inbox' }))
    await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'list'))
    await user.click(screen.getByRole('option', { name: new RegExp(PROPOSAL) }))
    await user.click((await openDecide(PROPOSAL)).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await screen.findByText('Decided on “Approve”')
    expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'detail')
    expect(screen.getByRole('button', { name: 'Next request' })).toBeVisible()
    await user.click(screen.getByRole('button', { name: 'Inbox' }))
    await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'list'))
  })

  it('has one of the comments and the menu to decide open at a time, as both cover the request, and closes the comments with the request', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    const user = userEvent.setup()
    renderApp({ path: '/desk', enrolled: true })
    await user.click(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }))
    await openComments()
    await openDecide()
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
    await openComments()
    await user.click(screen.getByRole('button', { name: 'Inbox' }))
    await user.click(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }))
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
  })

  it('opens the first request of the list with either key on the list screen, where none is open', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    const user = userEvent.setup()
    for (const key of ['j', 'k']) {
      const { unmount } = renderApp({ path: '/desk', enrolled: true })
      await screen.findByRole('option', { name: new RegExp(PROPOSAL) })
      expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'list')
      await user.keyboard(key)
      await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'detail'))
      expect(screen.getByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
      unmount()
    }
  })

  it('opens a request by a step that the back gesture undoes, and its way back does not stack the list twice', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/desk', enrolled: true })
    const index = (): number => history.location.state.__TSR_index
    const card = await screen.findByRole('option', { name: new RegExp(PROPOSAL) })
    const first = index()
    await user.click(card)
    await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'detail'))
    expect(index()).toBe(first + 1)
    act(() => history.back())
    await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'list'))
    await user.click(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }))
    await user.click(await screen.findByRole('button', { name: 'Inbox' }))
    await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'list'))
    expect(index()).toBe(first)
  })

  it('has no way back where the list and the open request are side by side, and opens a request at once', async () => {
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(document.querySelector('.desk')).not.toHaveAttribute('data-screen')
    expect(screen.queryByRole('button', { name: 'Inbox' })).toBeNull()
  })
})

describe('moving through the inbox with the keys', () => {
  it('goes through the requests as the one list shows them, a question between two decisions, and stops at the ends', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await user.keyboard('j')
    expect(await screen.findByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    await user.keyboard('j')
    expect(await screen.findByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
    await user.keyboard('j')
    expect(screen.getByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
  })
})
