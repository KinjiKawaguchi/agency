import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView, type Explanation, type TeamRequest, type TeamView } from '@/api/teamview'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { watchForRelayListener } from '@/test/pageRelay'
import { createTestNode } from '@/test/testDevice'
import { FROM_RELAY, FROM_RELAY_ABOUT } from '@/entities/explanation'
import { FakeRecognition, installRecognition } from '@/test/fakeRecognition'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// An open request with a page (the owner's mock v3 of 12/15): the page fills the main pane under one header bar, whose two buttons open the drawer of the comments and the menu
// to decide. A comment may be about a place, which its signed text names in its first line; what the page recommends is told as the page's and decides nothing. The relay is stood in for by
// messages from the frame's window.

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

/** The header's two buttons: the drawer's and Decide. */
const tools = () => within(screen.getByRole('group', { name: 'Comment and decide' }))
const drawerButton = () => tools().getByRole('button', { name: /^Add a comment/ })
/** Decide in the header: the first button of the name, the one in its menu being the box's own. */
const decideButton = (): HTMLElement => tools().getAllByRole('button', { name: 'Decide' })[0] as HTMLElement
const frameOf = (): HTMLIFrameElement => screen.getByTitle('Lead’s page') as HTMLIFrameElement
const say = (data: string): void => act(() => void window.dispatchEvent(new MessageEvent('message', { data, source: frameOf().contentWindow as MessageEventSource })))

/** Opens the proposal with its page, and has the relay draw the page and list its places. */
async function open(view: TeamView = withPage()) {
  const node = createTestNode({ richRequests: true, view })
  const listening = watchForRelayListener()
  renderApp({ node, path: PROPOSAL_OPEN, enrolled: true })
  await screen.findByRole('heading', { level: 2, name: PROPOSAL })
  await screen.findByTitle('Lead’s page')
  await listening()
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
  it('has the page in its main pane under one bar with its buttons, and no first post until the drawer is opened', async () => {
    const user = userEvent.setup()
    await open()
    const article = screen.getByRole('article')
    expect(article).toHaveClass('is-request')
    expect(article.querySelector('.page-pane iframe')).toBe(frameOf())
    expect(within(article).getByText('Not the app’s screen')).toBeVisible()
    // Its scripts do not run here, so no part of it can be pressed for a comment.
    expect(tools().getAllByRole('button').map((button) => button.getAttribute('aria-label'))).toEqual(['Show this request in full screen', 'Add a comment', 'Decide'])
    expect(drawerButton()).toHaveAttribute('aria-pressed', 'false')
    expect(drawerButton()).toHaveAccessibleName('Add a comment')
    expect(decideButton()).toHaveAttribute('aria-expanded', 'false')
    expect(document.querySelector('.inbox-post.is-first')).toBeNull()
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()

    await user.click(drawerButton())
    expect(drawerButton()).toHaveAttribute('aria-pressed', 'true')
    const first = await waitFor(() => {
      const post = document.querySelector<HTMLElement>('.page-drawer .inbox-post.is-first')
      if (post === null || post.querySelector('.inbox-explanation') === null) throw new Error('The comments do not begin with the rest of the explanation yet.')
      return post
    })
    // The first post has the rest of the explanation and leaves the page out: it is drawn once, in the main pane.
    expect(within(first).getAllByText('Background').length).toBeGreaterThan(0)
    expect(first.querySelector('iframe')).toBeNull()
    expect(screen.getAllByTitle('Lead’s page')).toHaveLength(1)
  })

  it('has one drawer named Comments, with no tabs, which closes by its button again or by Close; Decide opens its menu, and a press outside closes it', async () => {
    const user = userEvent.setup()
    await open()
    const drawer = await openComments()
    expect(screen.queryByRole('tab')).toBeNull()
    expect(drawer.getByText('No comments yet')).toBeVisible()
    await user.click(drawer.getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
    await openComments()
    expect(screen.getByRole('complementary', { name: 'Comments' })).toBeVisible()
    await user.click(drawerButton())
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()

    await user.click(decideButton())
    expect(await screen.findByRole('group', { name: 'Options' })).toBeVisible()
    expect(decideButton()).toHaveAttribute('aria-expanded', 'true')
    await user.click(screen.getByRole('heading', { level: 2, name: PROPOSAL }))
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()
    await user.click(decideButton())
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()
  })

  it('has the options first in its menu, and the words open under them once one is chosen and close when it is taken back', async () => {
    const user = userEvent.setup()
    await open()
    const menu = await openDecide()
    expect(menu.getByRole('group', { name: 'Options' })).toBeVisible()
    expect(menu.queryByRole('textbox')).toBeNull()
    expect(menu.getByRole('button', { name: 'Decide' })).toBeDisabled()
    expect(menu.queryByRole('button', { name: 'Send a comment' })).toBeNull()

    const approve = menu.getByRole('checkbox', { name: /Approve/ })
    await user.click(approve)
    const words = menu.getByRole('textbox', { name: /^Comment/ })
    // What opens is under all of the options.
    expect(approve.closest('.inbox-options')?.nextElementSibling).toContainElement(words)
    expect(menu.getByRole('button', { name: 'Decide with “Approve”' })).toBeEnabled()
    expect(menu.queryByRole('button', { name: 'Send a comment' })).toBeNull()

    await user.click(approve)
    expect(approve).not.toBeChecked()
    expect(menu.queryByRole('textbox')).toBeNull()
    expect(menu.getByRole('button', { name: 'Decide' })).toBeDisabled()
  })

  it('sends the words with the decision, about a place with the place’s line first in the signed text', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    const menu = await openDecide()
    expect(menu.queryByRole('combobox', { name: 'About a place of the page' })).toBeNull()
    await user.click(menu.getByRole('checkbox', { name: /Approve/ }))
    const about = menu.getByRole('combobox', { name: 'About a place of the page' })
    expect(within(about).getAllByRole('option').map((option) => option.textContent)).toEqual(['The whole request', 'Cost per month', 'Approve'])
    await user.selectOptions(about, 'cost')
    await user.type(menu.getByRole('textbox', { name: /^Comment/ }), 'Within two weeks.')
    await user.click(menu.getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: '[place #cost: Cost per month]\nWithin two weeks.' })
  })

  it('chooses with a number key, which opens the menu with the words, and decides with ⌘ + Enter from them', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    await user.keyboard('1')
    const menu = await openDecide()
    expect(menu.getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    await user.type(menu.getByRole('textbox', { name: /^Comment/ }), 'Go.')
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: 'Go.' })
  })

  it('takes a comment without a decision', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    await openComments()
    await user.type(screen.getByRole('textbox', { name: 'Comment' }), 'Why two agents?')
    await user.click(within(screen.getByRole('complementary')).getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body.payload).toEqual({ text: 'Why two agents?' })
  })

  it('sends a comment from the drawer’s box with the place chosen there, and the place can be taken off', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    await openComments()
    await user.selectOptions(screen.getByRole('combobox', { name: 'About a place of the page' }), 'option-approve')
    expect(screen.getByText('About “Approve”')).toBeVisible()
    await user.click(screen.getByRole('button', { name: 'Not about a place' }))
    expect(screen.queryByText('About “Approve”')).toBeNull()
    await user.selectOptions(screen.getByRole('combobox', { name: 'About a place of the page' }), 'cost')
    const send = within(screen.getByRole('complementary')).getByRole('button', { name: 'Send a comment' })
    expect(send).toBeDisabled()
    await user.type(screen.getByRole('textbox', { name: 'Comment' }), 'Too high.')
    await user.click(send)
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body.payload).toEqual({ text: '[place #cost: Cost per month]\nToo high.' })
  })

  it('takes the comment in words spoken with talk’s microphone, and sends it only when Send a comment is pressed, listening stopped', async () => {
    const uninstall = installRecognition({ onDevice: 'available' })
    try {
      const user = userEvent.setup()
      const { node } = await open()
      await openComments()
      const box = within(screen.getByRole('complementary'))
      // The microphone's code is loaded when a field first asks for it.
      await user.click(await box.findByRole('button', { name: 'Voice input' }))
      await waitFor(() => expect(FakeRecognition.all.at(-1)?.isStarted).toBe(true))
      const listening = FakeRecognition.all.at(-1) as FakeRecognition
      act(() => listening.say({ text: 'Too high.', isFinal: true }))
      expect(box.getByRole('textbox', { name: 'Comment' })).toHaveValue('Too high.')
      expect(node.envelopes()).toHaveLength(0)
      await user.click(box.getByRole('button', { name: 'Send a comment' }))
      expect(listening.isAborted).toBe(true)
      await waitFor(() => expect(node.envelopes()).toHaveLength(1))
      expect(node.envelopes()[0]?.body.payload).toEqual({ text: 'Too high.' })
    } finally {
      uninstall()
    }
  })

  it('sends the drawer’s comment with Cmd or Ctrl and Enter, which its button names, and Enter alone is a new line', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    await openComments()
    const send = within(screen.getByRole('complementary')).getByRole('button', { name: 'Send a comment' })
    expect(send).toHaveAttribute('title', expect.stringMatching(/^Send a comment \((⌘|Ctrl) Enter\)$/))
    const field = screen.getByRole('textbox', { name: 'Comment' })
    // Empty: nothing is sent.
    await user.click(field)
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await user.type(field, 'Too high.{Enter}Ask again.')
    expect(field).toHaveValue('Too high.\nAsk again.')
    expect(node.envelopes()).toHaveLength(0)
    await user.keyboard('{Control>}{Enter}{/Control}')
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body.payload).toEqual({ text: 'Too high.\nAsk again.' })
  })

  it('sends a comment about a place, never the decision, from the comments’ box with an option picked', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await openComments()
    await user.selectOptions(screen.getByRole('combobox', { name: 'About a place of the page' }), 'cost')
    await user.type(screen.getByRole('textbox', { name: 'Comment' }), 'Only a note.')
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await waitFor(() => expect(node.envelopes()).toHaveLength(1))
    expect(node.envelopes()[0]?.body.payload).toEqual({ text: '[place #cost: Cost per month]\nOnly a note.' })
  })

  it('sends nothing from the drawer’s box by the Enter of an IME composition, or while the words are over the limit', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    await openComments()
    const field = screen.getByRole('textbox', { name: 'Comment' })
    await user.type(field, 'かんじ')
    fireEvent.keyDown(field, { key: 'Enter', metaKey: true, isComposing: true })
    fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true, keyCode: 229 })
    await user.clear(field)
    await user.click(field)
    await user.paste('x'.repeat(4001))
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 150))
    expect(node.envelopes()).toHaveLength(0)
  })

  it('tells what the page recommends as the page’s, picks nothing with it, and tells nothing of a key that is not an option', async () => {
    const user = userEvent.setup()
    await open()
    say(`${FROM_RELAY_ABOUT.recommends}reject-x`)
    await openDecide()
    expect(screen.queryByText(/page recommends/)).toBeNull()
    await user.click(decideButton())
    say(`${FROM_RELAY_ABOUT.recommends}approve`)
    await openDecide()
    // The page's recommendation is the mark on its option, and nothing more: no note above the options.
    expect(screen.getAllByText(/page recommends/)).toHaveLength(1)
    const approve = screen.getByRole('checkbox', { name: /Approve/ })
    expect(approve).not.toBeChecked()
    expect(within(approve.closest('label') as HTMLElement).getByText('The page recommends')).toBeVisible()
    expect((await openDecide()).getByRole('button', { name: 'Decide' })).toBeDisabled()
  })

  it('heads a comment about a place with the words of that place only, says when the page no longer has it, and begins the list with the rest of the explanation', async () => {
    const thread = [
      { from: 'alice', by: 'alice', text: '[place #cost: Cost per month]\nToo high.', at: '2026-12-10T09:00:00Z' },
      { from: 'lead', text: 'Lowered it to one week.', at: '2026-12-10T10:00:00Z' },
      { from: 'alice', by: 'alice', text: '[place #gone: An old section]\nStill unclear.', at: '2026-12-10T11:00:00Z' },
    ]
    await open(withPage({ thread }))
    expect(drawerButton()).toHaveAccessibleName('Add a comment (3)')
    const drawer = await openComments()
    const posts = [...document.querySelectorAll<HTMLElement>('.page-drawer .inbox-post')]
    expect(posts.map((post) => post.querySelector('.inbox-post-place')?.firstChild?.textContent)).toEqual([undefined, '“Cost per month”', undefined, '“An old section”'])
    expect(posts[0]).toHaveClass('is-first')
    expect(within(posts[3] as HTMLElement).getByText('Not a place of the page as it is now')).toBeInTheDocument()
    expect(within(posts[1] as HTMLElement).queryByText('Not a place of the page as it is now')).toBeNull()
    expect(within(posts[1] as HTMLElement).getByText('Too high.')).toBeVisible()
    // The page is drawn without its scripts here, so the words lead nowhere: they are no button.
    expect(drawer.queryByRole('button', { name: /Cost per month/ })).toBeNull()
    expect(screen.queryByText(/\[place #/)).toBeNull()
  })
})

describe('the list beside an open request', () => {
  it('is shown and as wide as it was kept though it was kept hidden, wider by its edge, with no button there', async () => {
    const user = userEvent.setup()
    window.localStorage.setItem('agency.sidebar.inbox', JSON.stringify({ hidden: true, width: 340 }))
    await open()
    expect(screen.getByRole('option', { name: new RegExp(PROPOSAL) })).toHaveAttribute('aria-selected', 'true')
    const edge = screen.getByRole('separator', { name: 'Width of the list' })
    expect(edge).toHaveAttribute('aria-valuenow', '340')
    expect([...document.querySelectorAll('#desk-list > *')]).toEqual([document.querySelector('#desk-list > .sidebar-body'), edge])
    edge.focus()
    await user.keyboard('{ArrowRight}')
    expect(JSON.parse(window.localStorage.getItem('agency.sidebar.inbox') ?? '{}')).toEqual({ hidden: false, width: 356 })
  })

  it('steps aside only for the button of the whole window, not for Enter on its edge, and is back at Escape', async () => {
    const user = userEvent.setup()
    await open()
    screen.getByRole('separator', { name: 'Width of the list' }).focus()
    await user.keyboard('{Enter}')
    expect(document.documentElement).not.toHaveAttribute('data-whole')
    await user.click(screen.getByRole('button', { name: 'Show this request in full screen' }))
    expect(document.documentElement).toHaveAttribute('data-whole', 'page')
    await user.keyboard('{Escape}')
    expect(document.documentElement).not.toHaveAttribute('data-whole')
  })
})

describe('the comments of a request, as a sidebar', () => {
  it('is hidden at first, is made wider by its edge, and stays open and as wide over a new visit until it is closed', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    expect(screen.queryByRole('separator', { name: 'Width of the comments' })).toBeNull()
    await user.click(drawerButton())
    const edge = screen.getByRole('separator', { name: 'Width of the comments' })
    expect(edge).toHaveAttribute('aria-valuenow', '320')
    edge.focus()
    await user.keyboard('{ArrowLeft}')
    expect(JSON.parse(window.localStorage.getItem('agency.sidebar.drawer') ?? '{}')).toEqual({ hidden: false, width: 336 })
    cleanup()
    renderApp({ node, path: PROPOSAL_OPEN, enrolled: true })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(await screen.findByRole('separator', { name: 'Width of the comments' })).toHaveAttribute('aria-valuenow', '336')
    expect(await screen.findByRole('complementary', { name: 'Comments' })).toBeVisible()
    await user.click(screen.getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
    expect(JSON.parse(window.localStorage.getItem('agency.sidebar.drawer') ?? '{}')).toEqual({ hidden: true, width: 336 })
    await user.click(drawerButton())
    screen.getByRole('separator', { name: 'Width of the comments' }).focus()
    await user.keyboard('{Enter}')
    expect(screen.queryByRole('complementary', { name: 'Comments' })).toBeNull()
    expect(JSON.parse(window.localStorage.getItem('agency.sidebar.drawer') ?? '{}')).toEqual({ hidden: true, width: 336 })
  })
})
