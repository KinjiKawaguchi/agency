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
const PLACES = [{ id: 'cost', heading: 'Cost per month' }]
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

async function open() {
  const listening = watchForRelayListener()
  renderApp({ node: createTestNode({ richRequests: true, view }), path: PROPOSAL_OPEN, enrolled: true })
  await screen.findByTitle('Lead’s page')
  await listening()
  const toRelay = vi.spyOn(frameOf().contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
  say(FROM_RELAY.ready)
  await waitFor(() => expect(toRelay.mock.calls.some(([text]) => (JSON.parse(text as string) as { kind: string }).kind === 'page')).toBe(true))
  say(FROM_RELAY.drawn)
  await act(async () => undefined)
  say(`${FROM_RELAY_ABOUT.places}${JSON.stringify(PLACES)}`)
  const sent = (): unknown[] => toRelay.mock.calls.map(([text]) => JSON.parse(text as string) as unknown)
  return { sent }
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
  const mode = () => tools().getByRole('button', { name: 'Comment mode' })

  it('is asked for from the head with nothing open, and the part that is pressed opens the comments on it', async () => {
    const user = userEvent.setup()
    const { sent } = await open()
    await user.click(mode())
    expect(sent().at(-1)).toEqual({ kind: 'pick' })
    expect(mode()).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByText('Press the part of the page your comment is about. Escape stops.')).toHaveAttribute('role', 'status')
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    const field = await screen.findByRole('textbox', { name: 'Comment' })
    expect(field).toHaveFocus()
    expect(screen.getByRole('combobox', { name: 'About a place of the page' })).toHaveValue('cost')
    expect(mode()).toHaveAttribute('aria-pressed', 'false')
  })

  it('takes the menu to decide away, and its part goes to the comments', async () => {
    const user = userEvent.setup()
    await open()
    await openWords(user)
    await user.click(mode())
    expect(document.querySelector('.inbox-decide-menu')).toBeNull()
    expect(mode()).toHaveAttribute('aria-pressed', 'true')
    say(`${FROM_RELAY_ABOUT.picked}cost`)
    expect(await screen.findByRole('textbox', { name: 'Comment' })).toHaveFocus()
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
    { from: 'alice', by: 'alice', text: '[place #cost: Cost per month]\nToo high.', at: '2026-12-10T09:00:00Z' },
    { from: 'lead', text: '[place #cost: Cost per month]\nLowered it.', at: '2026-12-10T10:00:00Z' },
    { from: 'lead', text: '[place #gone: An old section]\nStill here?', at: '2026-12-10T11:00:00Z' },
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

  it('are drawn on a listed place by the box the relay says, numbered as the comments are, and none before it says one', async () => {
    await openWithPins()
    expect(pins()).toEqual([])
    say(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 20, 100, 300, 50]])}`)
    expect(pins().map((pin) => pin.textContent)).toEqual(['1', '2'])
    expect(pins().map((pin) => [pin.style.left, pin.style.top])).toEqual([['292px', '88px'], ['268px', '88px']])
    expect(pins()[0]).toHaveAccessibleName('Comment 1: Cost per month')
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

  it('open their comment in the drawer, marked, and are marked while the comment is pointed at', async () => {
    const user = userEvent.setup()
    await openWithPins()
    say(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 20, 100, 300, 50]])}`)
    await user.click(pins()[1] as HTMLElement)
    await openComments()
    const second = document.getElementById('page-comment-2') as HTMLElement
    expect(second).toHaveClass('is-marked')
    expect(pins()[1]).toHaveClass('is-marked')
    await user.hover(document.getElementById('page-comment-1') as HTMLElement)
    expect(pins()[0]).toHaveClass('is-marked')
    expect(pins()[1]).not.toHaveClass('is-marked')
  })
})
