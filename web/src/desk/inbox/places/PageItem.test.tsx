import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView, type Explanation, type TeamRequest, type TeamView } from '../../../api/teamview'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'
import { FROM_RELAY, FROM_RELAY_ABOUT } from '../page/relayWords'

// An open request with a page (the owner's layout of 12/11): the page takes the main area, and the header holds the thread, the comments on the page's places and the box to decide. A comment may be
// about a place, which its signed text names in its first line; what the page recommends is told as the page's and decides nothing. The relay is stood in for by messages from the frame's window.

const PROPOSAL = 'Add a second frontend agent'
const PLACES = [
  { id: 'cost', heading: 'Cost per month' },
  { id: 'option-approve', heading: 'Approve' },
]
const page = { html: '<section id="cost"><h2>Cost per month</h2></section>', fallback: 'The cost of a second agent.' }

function viewWith(change: Partial<TeamRequest>): TeamView {
  return { ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? { ...request, ...change } : request)) }
}

const explanation = { summary: 'Decide whether a second agent joins.', background: { about: 'It is about the second agent.', whyNow: 'The release is near.', ifNobodyDecides: 'The release moves.' }, parts: [], page } as unknown as Explanation

const withPage = (change: Partial<TeamRequest> = {}): TeamView => viewWith({ explanation, ...change })

/** The header's buttons: the thread, the comments on the page and Decide. */
const tools = () => within(screen.getByRole('group', { name: 'The thread, the comments on the page and the decision' }))
const frameOf = (): HTMLIFrameElement => screen.getByTitle('Lead’s page') as HTMLIFrameElement
const say = (data: string): void => act(() => void window.dispatchEvent(new MessageEvent('message', { data, source: frameOf().contentWindow as MessageEventSource })))

/** Opens the proposal with its page, and has the relay draw the page and list its places. */
async function open(view: TeamView = withPage()) {
  const node = createTestNode({ richRequests: true, view })
  renderApp({ node, path: '/desk', enrolled: true })
  await screen.findByRole('heading', { level: 2, name: PROPOSAL })
  await screen.findByTitle('Lead’s page')
  const toRelay = vi.spyOn(frameOf().contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
  say(FROM_RELAY.ready)
  await waitFor(() => expect(toRelay).toHaveBeenCalled())
  say(FROM_RELAY.drawn)
  // The relay says the places in a message of its own, after the app has taken `drawn`.
  await act(async () => undefined)
  say(`${FROM_RELAY_ABOUT.places}${JSON.stringify(PLACES)}`)
  return { node, toRelay }
}

describe('an open request with a page', () => {
  it('has the page in its main area and the thread, the comments and Decide in its header, and no first post until the thread is opened', async () => {
    const user = userEvent.setup()
    await open()
    const article = screen.getByRole('article')
    expect(article).toHaveClass('is-page')
    expect(article.querySelector('.inbox-page-main iframe')).toBe(frameOf())
    expect(tools().getByRole('button', { name: /^Thread/ })).toHaveAttribute('aria-expanded', 'false')
    expect(tools().getByRole('button', { name: 'Comments on the page' })).toBeVisible()
    expect(tools().getByRole('button', { name: 'Decide' })).toBeVisible()
    expect(document.querySelector('.inbox-post.is-first')).toBeNull()
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()

    await user.click(tools().getByRole('button', { name: /^Thread/ }))
    const first = await waitFor(() => {
      const post = document.querySelector('.inbox-post.is-first') as HTMLElement | null
      expect(post?.querySelector('.inbox-explanation')).not.toBeNull()
      return post as HTMLElement
    })
    // The first post has the rest of the explanation and leaves the page out: it is drawn once, in the main area.
    expect(within(first).getAllByText('Background').length).toBeGreaterThan(0)
    expect(first.querySelector('iframe')).toBeNull()
    expect(screen.getAllByTitle('Lead’s page')).toHaveLength(1)
  })

  it('opens one of its panels at a time, and closes it by its button again or by Close', async () => {
    const user = userEvent.setup()
    await open()
    await user.click(tools().getByRole('button', { name: 'Decide' }))
    expect(screen.getByRole('group', { name: 'Options' })).toBeVisible()
    await user.click(tools().getByRole('button', { name: 'Comments on the page' }))
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()
    expect(screen.getByText(/No comment is about a place of the page yet/)).toBeVisible()
    await user.click(screen.getByRole('button', { name: 'Close' }))
    expect(screen.queryByText(/No comment is about a place of the page yet/)).toBeNull()
  })

  it('sends a comment about a place with the place’s line first in the signed text, and one about the whole request without it', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    await user.click(tools().getByRole('button', { name: 'Decide' }))
    const about = screen.getByRole('combobox', { name: 'About a place of the page' })
    expect(within(about).getAllByRole('option').map((option) => option.textContent)).toEqual(['The whole request', 'Cost per month', 'Approve'])
    await user.selectOptions(about, 'cost')
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Too high for two weeks.')
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body.payload).toEqual({ text: '[place #cost: Cost per month]\nToo high for two weeks.' })
  })

  it('tells what the page recommends as the page’s, picks nothing with it, and tells nothing of a key that is not an option', async () => {
    const user = userEvent.setup()
    await open()
    say(`${FROM_RELAY_ABOUT.recommends}reject-x`)
    await user.click(tools().getByRole('button', { name: 'Decide' }))
    expect(screen.queryByText(/page recommends/)).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Close' }))
    say(`${FROM_RELAY_ABOUT.recommends}approve`)
    await user.click(tools().getByRole('button', { name: 'Decide' }))
    expect(screen.getByText('Lead’s page recommends “Approve”. It decides nothing: only Decide here does, signed in this browser.')).toBeVisible()
    const approve = screen.getByRole('checkbox', { name: /Approve/ })
    expect(approve).not.toBeChecked()
    expect(within(approve.closest('label') as HTMLElement).getByText('The page recommends')).toBeVisible()
    expect(within(screen.getByRole('region', { name: 'Decide' })).getByRole('button', { name: 'Decide' })).toBeDisabled()
  })

  it('lists the comments of the thread by the place they are about, and marks each in the thread', async () => {
    const user = userEvent.setup()
    const thread = [
      { from: 'alice', by: 'alice', text: '[place #cost: Cost per month]\nToo high.', at: '2026-12-10T09:00:00Z' },
      { from: 'lead', text: 'Lowered it to one week.', at: '2026-12-10T10:00:00Z' },
      { from: 'alice', by: 'alice', text: '[place #gone: An old section]\nStill unclear.', at: '2026-12-10T11:00:00Z' },
    ]
    await open(withPage({ thread }))
    await user.click(tools().getByRole('button', { name: 'Comments on the page (2)' }))
    const panel = screen.getByRole('region', { name: 'Comments on the page (2)' })
    const places = within(panel).getAllByRole('listitem').filter((item) => item.classList.contains('inbox-place'))
    expect(places.map((place) => place.querySelector('b')?.textContent)).toEqual(['Cost per month', 'An old section'])
    expect(within(places[0] as HTMLElement).getByText('Too high.')).toBeVisible()
    expect(within(places[1] as HTMLElement).getByText('Not a place of the page as it is now')).toBeVisible()
    expect(within(panel).queryByText('Lowered it to one week.')).toBeNull()

    await user.click(tools().getByRole('button', { name: 'Thread (3)' }))
    expect(screen.getByText('About “Cost per month”')).toBeVisible()
    expect(screen.queryByText(/\[place #/)).toBeNull()
  })
})

describe('the list beside an open request', () => {
  it('can be hidden and shown again, and stays as it was left', async () => {
    const user = userEvent.setup()
    window.localStorage.removeItem('agency.inbox.listHidden')
    await open()
    await user.click(screen.getByRole('button', { name: 'Hide the list' }))
    expect(document.querySelector('.desk')).toHaveAttribute('data-list', 'hidden')
    expect(screen.queryByRole('searchbox')).toBeNull()
    expect(window.localStorage.getItem('agency.inbox.listHidden')).toBe('true')
    await user.click(screen.getByRole('button', { name: 'Show the list' }))
    expect(document.querySelector('.desk')).not.toHaveAttribute('data-list')
    expect(window.localStorage.getItem('agency.inbox.listHidden')).toBeNull()
  })
})
