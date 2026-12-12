import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView } from '../../api/teamview'
import { renderApp } from '../../test/render'
import { createTestNode } from '../../test/testDevice'

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

type Watcher = { callback: IntersectionObserverCallback; target: Element | undefined }
const watchers: Watcher[] = []

/** A browser that says, when the test tells it to, that the box to decide is out of view. */
function stubIntersectionObserver(): void {
  watchers.length = 0
  class Stub {
    private readonly watcher: Watcher
    constructor(callback: IntersectionObserverCallback) {
      this.watcher = { callback, target: undefined }
      watchers.push(this.watcher)
    }
    observe(target: Element): void {
      this.watcher.target = target
    }
    disconnect(): void {}
    unobserve(): void {}
    takeRecords(): IntersectionObserverEntry[] {
      return []
    }
  }
  Object.defineProperty(window, 'IntersectionObserver', { value: Stub, configurable: true })
}

const setBoxInView = (isInView: boolean): void => {
  for (const { callback, target } of watchers) if (target?.classList.contains('inbox-act')) act(() => callback([{ isIntersecting: isInView, intersectionRatio: isInView ? 1 : 0, target } as IntersectionObserverEntry], {} as IntersectionObserver))
}

/** A browser whose window is as wide as the queries asked for say. */
function stubMatchMedia(matching: readonly string[]): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: matching.includes(query), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

afterEach(() => {
  Reflect.deleteProperty(window, 'IntersectionObserver')
  Reflect.deleteProperty(window, 'matchMedia')
})

describe('the bar that keeps deciding in reach', () => {
  it('is not drawn while the box to decide is in view, and is drawn once it is out of view', async () => {
    stubIntersectionObserver()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(screen.queryByRole('group', { name: 'Decide or comment' })).not.toBeInTheDocument()
    setBoxInView(false)
    expect(await screen.findByRole('group', { name: 'Decide or comment' })).toBeInTheDocument()
    setBoxInView(true)
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Decide or comment' })).not.toBeInTheDocument())
  })

  it('is one button before an option is picked, and decides with the option at once after, with a second button to comment', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    const { node } = renderApp({ path: '/desk' })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    setBoxInView(false)
    const bar = await screen.findByRole('group', { name: 'Decide or comment' })
    expect(within(bar).getAllByRole('button').map((button) => button.textContent)).toEqual(['Decide with “Approve”', 'Comment'])
    await user.click(within(bar).getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve' })
  })

  it('is one button that opens the box, for a decision that nothing is picked for, and a reply for a question', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    setBoxInView(false)
    expect(within(await screen.findByRole('group', { name: 'Decide or comment' })).getAllByRole('button').map((button) => button.textContent)).toEqual(['Decide or comment'])
    await user.click(screen.getByRole('option', { name: new RegExp(QUESTION) }))
    await screen.findByRole('heading', { level: 2, name: QUESTION })
    setBoxInView(false)
    expect(within(await screen.findByRole('group', { name: 'Decide or comment' })).getAllByRole('button').map((button) => button.textContent)).toEqual(['Reply'])
  })

  it('replies to a question with the option at once, and has no comment button for it', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    await user.click(await screen.findByRole('checkbox', { name: /SQLite/ }))
    setBoxInView(false)
    const bar = await screen.findByRole('group', { name: 'Decide or comment' })
    expect(within(bar).getAllByRole('button').map((button) => button.textContent)).toEqual(['Reply with “SQLite”'])
  })

  it('goes back to the one button that opens the box once the chosen option is cleared', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('checkbox', { name: /Approve/ }))
    setBoxInView(false)
    const bar = await screen.findByRole('group', { name: 'Decide or comment' })
    expect(within(bar).getAllByRole('button').map((button) => button.textContent)).toEqual(['Decide or comment'])
  })

  it('keeps the chosen option when the sheet is closed with Escape, and clears it from the sheet by pressing it again', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    setBoxInView(false)
    await user.click(await screen.findByRole('button', { name: 'Decide or comment' }))
    await user.click(within(await screen.findByRole('dialog', { name: 'Decide' })).getByRole('checkbox', { name: /Approve/ }))
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    await user.click(within(await screen.findByRole('group', { name: 'Decide or comment' })).getByRole('button', { name: 'Comment' }))
    const sheet = await screen.findByRole('dialog', { name: 'Decide' })
    expect(within(sheet).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
    await user.click(within(sheet).getByRole('checkbox', { name: /Approve/ }))
    expect(within(sheet).getByRole('checkbox', { name: /Approve/ })).not.toBeChecked()
    expect(within(sheet).getByRole('button', { name: 'Decide' })).toBeDisabled()
  })

  it('opens the box in a sheet, moves focus into it, closes with Escape and gives the focus back, and decides from it', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    const { node } = renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    setBoxInView(false)
    const opener = within(await screen.findByRole('group', { name: 'Decide or comment' })).getByRole('button', { name: 'Decide or comment' })
    await user.click(opener)
    const sheet = await screen.findByRole('dialog', { name: 'Decide' })
    expect(sheet).toContainElement(document.activeElement as HTMLElement)
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    await waitFor(() => expect(document.activeElement).toBe(screen.queryByRole('button', { name: 'Decide or comment' }) ?? opener))
    await user.click(screen.getByRole('button', { name: 'Decide or comment' }))
    const again = await screen.findByRole('dialog', { name: 'Decide' })
    await user.click(within(again).getByRole('checkbox', { name: /Reject/ }))
    await user.click(within(again).getByRole('button', { name: 'Decide with “Reject”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'reject' })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('is modal: Tab goes round its controls, and j and k do not move the list behind it', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    setBoxInView(false)
    await user.click(await screen.findByRole('button', { name: 'Decide or comment' }))
    const sheet = await screen.findByRole('dialog', { name: 'Decide' })
    const controls = within(sheet).getAllByRole('button').concat(within(sheet).getAllByRole('checkbox'), within(sheet).getAllByRole('textbox'))
    const last = [...sheet.querySelectorAll<HTMLElement>('input, textarea, button:not([disabled])')].at(-1) as HTMLElement
    expect(controls.length).toBeGreaterThan(3)
    last.focus()
    await user.tab()
    expect(sheet).toContainElement(document.activeElement as HTMLElement)
    expect(document.activeElement).toBe(sheet.querySelector('input, textarea, button:not([disabled])'))
    await user.tab({ shift: true })
    expect(document.activeElement).toBe(last)
    // With a checkbox in focus, which is not a field for typing, the keys of the list are held back by the sheet.
    within(sheet).getAllByRole('checkbox')[0]?.focus()
    await user.keyboard('j')
    expect(screen.getByRole('dialog', { name: 'Decide' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL, hidden: true })).toBeInTheDocument()
  })

  it('closes from its button and from a press outside it', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    setBoxInView(false)
    await user.click(await screen.findByRole('button', { name: 'Decide or comment' }))
    await user.click(within(await screen.findByRole('dialog', { name: 'Decide' })).getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Decide or comment' }))
    await screen.findByRole('dialog', { name: 'Decide' })
    await user.pointer({ keys: '[MouseLeft]', target: document.querySelector('.inbox-sheet-wrap') as Element })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('is for a request the viewer decides: one that waits for another has none', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    renderApp({ path: '/desk', view: { ...sampleTeamView, requests: sampleTeamView.requests.map((request) => ({ ...request, to: 'frontend' })) } })
    await user.click(await screen.findAllByRole('option').then((all) => all[0] as HTMLElement))
    setBoxInView(false)
    expect(screen.queryByRole('group', { name: 'Decide or comment' })).not.toBeInTheDocument()
  })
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
    expect(card.querySelector('.inbox-new-dot')).not.toBeNull()
    expect(document.querySelector('article.inbox-item')).toBeNull()
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[key]).toBe(0)
    await userEvent.setup().click(card)
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}')[key]).toBe(1))
  })

  it('has a way back to the list from a link to a request that is not there, and does not open another', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    renderApp({ path: '/desk?item=acme%3Aapp%3Ar-gone' })
    expect(await screen.findByText('This request is not in the inbox. It was decided, or it no longer waits for your answer.')).toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: PROPOSAL })).toBeNull()
    await userEvent.setup().click(screen.getByRole('button', { name: /Inbox$/ }))
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(screen.queryByText(/is not in the inbox/)).toBeNull()
  })

  it('is the list until a request is opened, which is a screen of its own with a way back, and goes back to the list once it is decided', async () => {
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
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(document.querySelector('.desk')).toHaveAttribute('data-screen', 'list'))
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
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    expect(document.querySelector('.desk')).not.toHaveAttribute('data-screen')
    expect(document.querySelector('.inbox-back')).toBeNull()
  })
})

describe('moving through the inbox with the keys', () => {
  it('follows the list as it is shown: it steps over a group that is folded', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await user.click(within(screen.getByRole('heading', { level: 2, name: /Needs a decision/ })).getByRole('button'))
    await user.keyboard('j')
    expect(await screen.findByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: PENDING })).not.toBeInTheDocument()
  })

  it('opens the first request of the list with either key when the open one is in a group that is folded', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await user.keyboard('jj')
    expect(await screen.findByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    await user.click(within(screen.getByRole('heading', { level: 2, name: /^Questions/ })).getByRole('button'))
    await user.keyboard('j')
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
  })

  it('goes through the decisions, then the questions, when nothing is folded, and stops at the ends', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await user.keyboard('j')
    expect(await screen.findByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
    await user.keyboard('j')
    expect(await screen.findByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    await user.keyboard('j')
    expect(screen.getByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
  })
})
