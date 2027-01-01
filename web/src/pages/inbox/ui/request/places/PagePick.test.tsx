import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { flushSync } from 'react-dom'
import { sampleTeamView, type Explanation, type TeamView } from '@/api/teamview'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { watchForRelayListener } from '@/test/pageRelay'
import { createTestNode } from '@/test/testDevice'
import { FROM_RELAY, FROM_RELAY_ABOUT } from '@/entities/explanation'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// A place picked in the page itself, where the page runs its scripts (the engine is taken as measured, and the relay's thread as apart): the header asks the relay for a pick, a place the relay names
// is what the words are about, and the pick ends when the owner stops it or closes the box.

vi.mock('@/entities/explanation/ui/page/thread', async (original) => ({ ...(await original<object>()), isMeasuredEngine: () => true, isThreadApart: async () => true }))

const PROPOSAL = 'Add a second frontend agent'
const PLACES = [{ id: 'cost', heading: 'Cost per month' }, { id: 'estimate', heading: 'Estimate' }]
const explanation = { summary: 'Decide.', background: { about: 'About.', whyNow: 'Now.', ifNobodyDecides: 'Later.' }, parts: [], page: { html: '<section id="cost"><h2>Cost per month</h2></section>', fallback: 'The cost.' } } as unknown as Explanation
const view: TeamView = { ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? { ...request, explanation } : request)) }

/** Decide in the header: the first button of the name, the one in its menu being the box's own. */
const decideButton = (): HTMLElement => tools().getAllByRole('button', { name: 'Decide' })[0] as HTMLElement
/** Opens the menu to decide and chooses an option: the words, and the place they are about, open under it. */
async function openWords(user: ReturnType<typeof userEvent.setup>) {
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
}
const frameOf = (): HTMLIFrameElement => screen.getByTitle('Lead’s page') as HTMLIFrameElement
const say = (data: string): void => act(() => void window.dispatchEvent(new MessageEvent('message', { data, source: frameOf().contentWindow as MessageEventSource })))
const tools = () => within(screen.getByRole('group', { name: 'Comment and decide' }))

async function open(options: Parameters<typeof createTestNode>[0] = {}) {
  const listening = watchForRelayListener()
  const node = createTestNode({ richRequests: true, view, ...options })
  renderApp({ node, path: PROPOSAL_OPEN, enrolled: true })
  await screen.findByTitle('Lead’s page')
  await listening()
  const toRelay = vi.spyOn(frameOf().contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
  say(FROM_RELAY.ready)
  await waitFor(() => expect(toRelay.mock.calls.some(([text]) => (JSON.parse(text as string) as { kind: string }).kind === 'page')).toBe(true))
  say(FROM_RELAY.drawn)
  await act(async () => undefined)
  say(`${FROM_RELAY_ABOUT.places}${JSON.stringify(PLACES)}`)
  const sent = (): unknown[] => toRelay.mock.calls.map(([text]) => JSON.parse(text as string) as unknown)
  return { sent, node }
}

describe('a place picked in the page', () => {
  it('is asked of the relay, and the place it names is what the words are about', async () => {
    const user = userEvent.setup()
    const { sent } = await open()
    await openWords(user)
    await user.click(screen.getByRole('button', { name: 'Pick a place in the page' }))
    expect(sent().at(-1)).toEqual({ kind: 'pick' })
    expect(screen.getByText('Press a place in the page. Escape in the page stops.')).toHaveAttribute('role', 'status')
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    expect(screen.getByRole('combobox', { name: 'About a place of the page' })).toHaveValue('cost')
    expect(screen.getByRole('button', { name: 'Pick a place in the page' })).toBeVisible()
  })

  it('ends at Escape, which leaves the menu to decide open for the next pick', async () => {
    const { sent } = await open()
    await openWords(userEvent.setup())
    fireEvent.click(screen.getByRole('button', { name: 'Pick a place in the page' }))
    // A browser draws what one listener changed before the next one has the key; a key dispatched from here would not: so the listeners run one after another.
    const key = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })
    const drawNow = (): void => flushSync(() => undefined)
    window.addEventListener('keydown', drawNow, true)
    act(() => void document.body.dispatchEvent(key))
    window.removeEventListener('keydown', drawNow, true)
    expect(sent().at(-1)).toEqual({ kind: 'pick-end' })
    expect(screen.getByRole('button', { name: 'Pick a place in the page' })).toBeVisible()
  })

  it('is not taken for a place the relay did not list', async () => {
    const user = userEvent.setup()
    await open()
    await openWords(user)
    await user.click(screen.getByRole('button', { name: 'Pick a place in the page' }))
    say(`${FROM_RELAY_ABOUT.picked}elsewhere`)
    expect(screen.getByRole('combobox', { name: 'About a place of the page' })).toHaveValue('')
  })

  it('ends when it is stopped, and when the box closes', async () => {
    const user = userEvent.setup()
    const { sent } = await open()
    await openWords(user)
    await user.click(screen.getByRole('button', { name: 'Pick a place in the page' }))
    await user.click(screen.getByRole('button', { name: 'Stop picking' }))
    expect(sent().at(-1)).toEqual({ kind: 'pick-end' })
    await user.click(screen.getByRole('button', { name: 'Pick a place in the page' }))
    await user.click(decideButton())
    expect(sent().at(-1)).toEqual({ kind: 'pick-end' })
  })

  it('is shown in the page when the quoted words of a comment about it are pressed', async () => {
    const user = userEvent.setup()
    const thread = [{ from: 'alice', by: 'alice', text: '[place #cost: Cost per month]\nToo high.', at: '2026-12-10T09:00:00Z' }]
    const withThread: TeamView = { ...view, requests: view.requests.map((request) => (request.title === PROPOSAL ? { ...request, thread } : request)) }
    const listening = watchForRelayListener()
    renderApp({ node: createTestNode({ richRequests: true, view: withThread }), path: PROPOSAL_OPEN, enrolled: true })
    await screen.findByTitle('Lead’s page')
    await listening()
    const toRelay = vi.spyOn(frameOf().contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
    say(FROM_RELAY.ready)
    await waitFor(() => expect(toRelay).toHaveBeenCalled())
    say(FROM_RELAY.drawn)
    await act(async () => undefined)
    say(`${FROM_RELAY_ABOUT.places}${JSON.stringify(PLACES)}`)
    const words = (await openComments()).getByRole('button', { name: '“Cost per month”' })
    expect(words).toHaveAttribute('title', 'Show it in the page')
    await user.click(words)
    expect(JSON.parse(toRelay.mock.calls.at(-1)?.[0] as string)).toEqual({ kind: 'show', place: 'cost' })
  })
})

describe('the comment mode', () => {
  const HOW = 'Press the part of the page your comment is about. Escape stops.'
  const mode = () => tools().getByRole('button', { name: 'Comment mode' })
  const boxAbout = (heading: string) => screen.findByRole('region', { name: `About “${heading}”` })

  it('opens a focused composer beside the picked section and keeps the draft when dismissed', async () => {
    const user = userEvent.setup()
    const { sent } = await open()
    await user.click(mode())
    expect(sent().at(-1)).toEqual({ kind: 'pick' })
    const afterRequest = sent().length
    expect(mode()).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByText(HOW)).toHaveAttribute('role', 'status')
    say(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 20, 100, 300, 50]])}`)
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    const composer = await screen.findByRole('region', { name: 'About “Cost per month”' })
    expect(composer.closest('.page-frame-box')).toBe(frameOf().parentElement)
    expect(composer.parentElement?.querySelector('.place-composer-outline')).toHaveStyle('top: 100px')
    expect(composer).toHaveStyle('--section-top: 132px')
    const field = within(composer).getByRole('textbox', { name: 'Comment' })
    // The box takes the focus just after it is drawn.
    await waitFor(() => expect(field).toHaveFocus())
    expect(screen.queryByRole('complementary', { name: 'Comments' })).not.toBeInTheDocument()
    expect(mode()).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByText(HOW)).not.toBeInTheDocument()
    expect(sent()).toHaveLength(afterRequest)
    expect(within(composer).getByRole('button', { name: 'Which devices can send comments' })).toBeVisible()
    expect(within(composer).queryByRole('button', { name: 'Not about a place' })).not.toBeInTheDocument()
    await user.type(field, 'Can we check the total?')
    await user.keyboard('{Escape}')
    expect(composer).not.toBeInTheDocument()
    const drawer = await openComments()
    expect(mode()).toHaveAttribute('aria-pressed', 'false')
    expect(sent().at(-1)).toEqual({ kind: 'pick-end' })
    expect(drawer.getByRole('textbox', { name: 'Comment' })).toHaveValue('Can we check the total?')
    const picker = drawer.getByRole('combobox', { name: 'About a place of the page' })
    expect(picker).toHaveValue('cost')
    expect(picker.closest('.inbox-place-picker')).toHaveClass('is-focus-only')
    expect(drawer.queryByRole('button', { name: 'Pick a place in the page' })).not.toBeInTheDocument()
  })

  it('goes on after a comment is on its way: the next section can be pressed, and Escape ends it', async () => {
    const user = userEvent.setup()
    const { sent, node } = await open({ requestHolds: true, outcome: 'queued' })
    await user.click(mode())
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    const composer = await boxAbout('Cost per month')
    await user.type(within(composer).getByRole('textbox', { name: 'Comment' }), 'Too high.')
    await user.click(within(composer).getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.envelopes()[0]?.body.payload).toEqual({ text: '[place #cost: Cost per month]\nToo high.' }))
    await waitFor(() => expect(composer).not.toBeInTheDocument())
    expect(mode()).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByText(HOW)).toBeVisible()
    expect(sent().at(-1)).toEqual({ kind: 'pick' })
    say(`${FROM_RELAY_ABOUT.picked}estimate`)
    await boxAbout('Estimate')
    await user.keyboard('{Escape}')
    expect(mode()).toHaveAttribute('aria-pressed', 'true')
    await user.keyboard('{Escape}')
    expect(mode()).toHaveAttribute('aria-pressed', 'false')
    expect(screen.queryByText(HOW)).not.toBeInTheDocument()
    expect(sent().at(-1)).toEqual({ kind: 'pick-end' })
  })

  it('ends once the team has the comment, as no other can be written before it answers', async () => {
    const user = userEvent.setup()
    const { sent } = await open({ requestHolds: true })
    await user.click(mode())
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    const composer = await boxAbout('Cost per month')
    await user.type(within(composer).getByRole('textbox', { name: 'Comment' }), 'Too high.')
    await user.click(within(composer).getByRole('button', { name: 'Send a comment' }))
    // The button goes with the answer, and the pick ends right after that draw.
    await waitFor(() => expect(sent().at(-1)).toEqual({ kind: 'pick-end' }))
    expect(tools().queryByRole('button', { name: 'Comment mode' })).not.toBeInTheDocument()
    expect(screen.queryByText(HOW)).not.toBeInTheDocument()
  })

  it('does not let the page move an open box to another section', async () => {
    const user = userEvent.setup()
    await open()
    await user.click(mode())
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    const composer = await boxAbout('Cost per month')
    await user.type(within(composer).getByRole('textbox', { name: 'Comment' }), 'Too high.')
    say(`${FROM_RELAY_ABOUT.picked}estimate`)
    expect(composer).toHaveAccessibleName('About “Cost per month”')
  })

  it('ends at its button while a box is open, which closes the box and keeps the words', async () => {
    const user = userEvent.setup()
    await open()
    await user.click(mode())
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    const composer = await boxAbout('Cost per month')
    await user.type(within(composer).getByRole('textbox', { name: 'Comment' }), 'Too high.')
    await user.click(mode())
    expect(composer).not.toBeInTheDocument()
    expect(mode()).toHaveAttribute('aria-pressed', 'false')
    expect((await openComments()).getByRole('textbox', { name: 'Comment' })).toHaveValue('Too high.')
  })

  it('takes the menu to decide away, and its part goes to the comments', async () => {
    const user = userEvent.setup()
    await open()
    await openWords(user)
    await user.click(mode())
    expect(document.querySelector('.inbox-decide-menu')).toBeNull()
    expect(mode()).toHaveAttribute('aria-pressed', 'true')
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    const field = await screen.findByRole('textbox', { name: 'Comment' })
    await waitFor(() => expect(field).toHaveFocus())
  })

  it('stops at its button and at Escape, which leaves the whole window as it is', async () => {
    const user = userEvent.setup()
    const { sent } = await open()
    await user.click(tools().getByRole('button', { name: 'Show this request in full screen' }))
    await user.click(mode())
    await user.click(mode())
    expect(sent().at(-1)).toEqual({ kind: 'pick-end' })
    await user.click(mode())
    await user.keyboard('{Escape}')
    expect(mode()).toHaveAttribute('aria-pressed', 'false')
    expect(document.documentElement.dataset.whole).toBe('page')
    await user.keyboard('{Escape}')
    expect(document.documentElement.dataset.whole).toBeUndefined()
  })
})

describe('the pins of the comments', () => {
  const thread = [
    { from: 'lead', text: '[place #cost: Cost per month]\nThe budget is current.', at: '2026-12-10T09:00:00Z' },
    { from: 'alice', by: 'alice', text: '[place #cost: Cost per month]\nCan we lower it?', at: '2026-12-10T10:00:00Z' },
    { from: 'lead', text: '[place #estimate: Estimate]\nThere is room.', at: '2026-12-10T11:00:00Z' },
    { from: 'lead', text: '[place #gone: An old section]\nStill here?', at: '2026-12-10T12:00:00Z' },
  ]
  const withThread: TeamView = { ...view, requests: view.requests.map((request) => (request.title === PROPOSAL ? { ...request, thread } : request)) }
  const pins = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('.page-pin')]

  async function openWithPins() {
    const listening = watchForRelayListener()
    renderApp({ node: createTestNode({ richRequests: true, view: withThread }), path: PROPOSAL_OPEN, enrolled: true })
    await screen.findByTitle('Lead’s page')
    await listening()
    const toRelay = vi.spyOn(frameOf().contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
    say(FROM_RELAY.ready)
    await waitFor(() => expect(toRelay.mock.calls.some(([text]) => (JSON.parse(text as string) as { kind: string }).kind === 'page')).toBe(true))
    say(FROM_RELAY.drawn)
    await act(async () => undefined)
    say(`${FROM_RELAY_ABOUT.places}${JSON.stringify(PLACES)}`)
  }

  it('counts each section’s comments in one pin and colours it for any contribution by the viewer', async () => {
    await openWithPins()
    expect(pins()).toEqual([])
    say(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 20, 100, 300, 50], ['estimate', 20, 200, 300, 50]])}`)
    expect(pins().map((pin) => pin.textContent)).toEqual(['2', '1'])
    expect(pins().map((pin) => [pin.style.left, pin.style.top])).toEqual([['292px', '88px'], ['292px', '188px']])
    expect(pins()[0]).toHaveAccessibleName('2 comments on “Cost per month”')
    expect(pins()[0]).toHaveClass('is-mine')
    expect(pins()[1]).not.toHaveClass('is-mine')
    // The pins are in the app's layer, beside the frame and never in it.
    expect(pins()[0]?.closest('.page-pins')?.parentElement).toBe(frameOf().parentElement)
  })

  it('are not drawn for a place the relay did not list, and move with the place', async () => {
    await openWithPins()
    say(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['gone', 0, 0, 100, 100]])}`)
    expect(pins()).toEqual([])
    say(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 0, 400, 100, 20]])}`)
    expect([pins()[0]?.style.left, pins()[0]?.style.top]).toEqual(['72px', '388px'])
  })

  it('opens and marks the selected section in the thread, with pointers back to its pin', async () => {
    const user = userEvent.setup()
    await openWithPins()
    say(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 20, 100, 300, 50], ['estimate', 20, 200, 300, 50]])}`)
    await user.click(pins()[0] as HTMLElement)
    await openComments()
    const first = document.getElementById('page-comment-1') as HTMLElement
    const second = document.getElementById('page-comment-2') as HTMLElement
    const third = document.getElementById('page-comment-3') as HTMLElement
    expect(first).toHaveClass('is-marked')
    expect(second).toHaveClass('is-marked')
    expect(third).not.toHaveClass('is-marked')
    await user.hover(second)
    expect(pins()[0]).toHaveClass('is-marked')
    expect(pins()[1]).not.toHaveClass('is-marked')
  })
})

describe('a quote from a request page', () => {
  const name = 'Comment on selection'
  const selected = (text: string, placeId = 'cost') => say(FROM_RELAY_ABOUT.selection + JSON.stringify({ placeId, text, left: 30, bottom: 108 }))
  const boxes = () => say(FROM_RELAY_ABOUT.boxes + '[["cost",20,100,300,50]]')

  beforeEach(() => {
    const measure = HTMLElement.prototype.getBoundingClientRect
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.classList.contains('page-pins')) return new DOMRect(0, 0, 640, 450)
      if (this.classList.contains('page-quote')) return new DOMRect(0, 0, 108, 32)
      return measure.call(this)
    })
  })
  afterEach(() => vi.restoreAllMocks())

  it('waits for the app button and keeps the heading and send state tied to the open quote', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    boxes()
    selected('Current cost')
    const offer = screen.getByRole('button', { name })
    expect(offer).toHaveTextContent('Comment')
    expect(offer.closest('.page-frame-box')).toBe(frameOf().parentElement)
    expect(screen.queryByRole('textbox', { name: 'Comment' })).not.toBeInTheDocument()
    expect(node.envelopes()).toHaveLength(0)
    offer.focus()
    await user.keyboard('{Enter}')
    const composer = await screen.findByRole('region', { name: 'About “Cost per month”' })
    expect(within(composer).getByText('Cost per month', { exact: true })).toBeVisible()
    expect(within(composer).getByText('“Current cost”')).toBeVisible()
    const field = within(composer).getByRole('textbox', { name: 'Comment' })
    expect(field).toHaveValue('')
    expect(field).toHaveAttribute('placeholder', 'Comment')
    const send = within(composer).getByRole('button', { name: 'Send a comment' })
    expect(send).toBeDisabled()
    fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true })
    fireEvent.keyDown(document.body, { key: 'Enter', ctrlKey: true })
    expect(node.envelopes()).toHaveLength(0)
    await user.type(field, 'Please check.')
    expect(send).toBeEnabled()
    selected('Another selection')
    expect(within(composer).getByText('“Current cost”')).toBeVisible()
    expect(screen.queryByRole('button', { name })).not.toBeInTheDocument()
    expect(field).toHaveValue('Please check.')
    expect(node.envelopes()).toHaveLength(0)
  })

  it('keeps the previewed quote in the comment that the viewer sends', async () => {
    const user = userEvent.setup()
    const { node } = await open()
    boxes()
    selected('<b>Current cost</b>')
    await user.click(screen.getByRole('button', { name }))
    const composer = await screen.findByRole('region', { name: 'About “Cost per month”' })
    expect(within(composer).getByText('“<b>Current cost</b>”')).toBeVisible()
    expect(composer.querySelector('b')).toBeNull()
    await user.type(within(composer).getByRole('textbox', { name: 'Comment' }), 'Please check.')
    await user.click(within(composer).getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.envelopes()[0]?.body.payload).toEqual({ text: '[place #cost: Cost per month]\n“<b>Current cost</b>”\nPlease check.' }))
    await waitFor(() => expect(composer).not.toBeInTheDocument())
  })

  it.each(['the Close button', 'Escape'])('closes the quoted composer with %s and keeps the draft', async (action) => {
    const user = userEvent.setup()
    const { node } = await open()
    boxes()
    selected('Current cost')
    await user.click(screen.getByRole('button', { name }))
    const composer = await screen.findByRole('region', { name: 'About “Cost per month”' })
    await user.type(within(composer).getByRole('textbox', { name: 'Comment' }), 'Please check.')
    if (action === 'Escape') await user.keyboard('{Escape}')
    else await user.click(within(composer).getByRole('button', { name: 'Close' }))
    expect(composer).not.toBeInTheDocument()
    const drawer = await openComments()
    expect(drawer.getByRole('textbox', { name: 'Comment' })).toHaveValue('“Current cost”\nPlease check.')
    expect(node.envelopes()).toHaveLength(0)
  })

  it.each(['the Close button', 'Escape'])('drops an unwritten quote when closed with %s', async (action) => {
    const user = userEvent.setup()
    await open()
    boxes()
    selected('Current cost')
    await user.click(screen.getByRole('button', { name }))
    const composer = await screen.findByRole('region', { name: 'About “Cost per month”' })
    if (action === 'Escape') await user.keyboard('{Escape}')
    else await user.click(within(composer).getByRole('button', { name: 'Close' }))
    expect(composer).not.toBeInTheDocument()
    const drawer = await openComments()
    expect(drawer.getByRole('textbox', { name: 'Comment' })).toHaveValue('')
  })

  it('offers nothing outside a listed section or over the whole comment limit', async () => {
    await open()
    boxes()
    selected('Current cost', 'elsewhere')
    expect(screen.queryByRole('button', { name })).not.toBeInTheDocument()
    const limit = 4000 - '[place #cost: Cost per month]\n“”'.length
    selected('a'.repeat(limit + 1))
    expect(screen.queryByRole('button', { name })).not.toBeInTheDocument()
    selected('a'.repeat(limit))
    expect(screen.getByRole('button', { name })).toBeVisible()
  })

  it('preserves drafts in both the drawer and the decision menu', async () => {
    const user = userEvent.setup()
    await open()
    boxes()
    const drawer = await openComments()
    const field = drawer.getByRole('textbox', { name: 'Comment' })
    await user.type(field, 'Already writing.')
    selected('Current cost')
    expect(field).toHaveValue('Already writing.')
    expect(screen.queryByRole('button', { name })).not.toBeInTheDocument()
    await user.click(drawer.getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('button', { name })).not.toBeInTheDocument()
    await openWords(user)
    selected('Current cost')
    expect(screen.queryByRole('button', { name })).not.toBeInTheDocument()
  })
})
