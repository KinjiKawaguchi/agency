import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '@/test/render'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

afterEach(() => window.localStorage.clear())

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'

const desk = () => document.querySelector('.desk')
const card = (title: string) => screen.findByRole('option', { name: new RegExp(title) })
const heading = (title: string) => screen.findByRole('heading', { level: 2, name: title })

describe('the inbox with no request open', () => {
  it('is the list alone: no request is opened by itself and no row is selected', async () => {
    renderApp({ path: '/desk' })
    expect(await card(PROPOSAL)).toHaveAttribute('aria-selected', 'false')
    expect(desk()).toHaveAttribute('data-screen', 'alone')
    expect(document.querySelector('article.inbox-item')).toBeNull()
  })

  it('shows the list though it was left hidden: it is the page', async () => {
    window.localStorage.setItem('agency.sidebar.inbox', JSON.stringify({ hidden: true, width: 300 }))
    renderApp({ path: '/desk' })
    expect(await card(PROPOSAL)).toBeInTheDocument()
    expect(desk()).not.toHaveAttribute('data-list')
  })

  it('opens the pressed request beside the list by a step that going back undoes', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/desk' })
    const index = (): number => history.location.state.__TSR_index
    const row = await card(PROPOSAL)
    const first = index()
    await user.click(row)
    expect(await heading(PROPOSAL)).toBeInTheDocument()
    expect(desk()).not.toHaveAttribute('data-screen')
    expect(index()).toBe(first + 1)
    act(() => history.back())
    await waitFor(() => expect(desk()).toHaveAttribute('data-screen', 'alone'))
    expect(document.querySelector('article.inbox-item')).toBeNull()
  })

  it('does not stack a second step when another request is opened beside the list', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/desk' })
    const index = (): number => history.location.state.__TSR_index
    const row = await card(PROPOSAL)
    const first = index()
    await user.click(row)
    await heading(PROPOSAL)
    await user.click(await card(QUESTION))
    await heading(QUESTION)
    expect(index()).toBe(first + 1)
  })

  it('holds still what the address opened, and lets move what is opened after it', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await heading(PROPOSAL)
    expect(desk()).toHaveAttribute('data-still')
    await user.click(await card(QUESTION))
    await heading(QUESTION)
    expect(desk()).not.toHaveAttribute('data-still')
    await user.click(await card(PROPOSAL))
    await heading(PROPOSAL)
    expect(desk()).not.toHaveAttribute('data-still')
  })

  it('lets move what is pressed in the list alone', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    await user.click(await card(PROPOSAL))
    await heading(PROPOSAL)
    expect(desk()).not.toHaveAttribute('data-still')
  })

  it('opens the first request of the list with either key, by a step that going back undoes', async () => {
    const user = userEvent.setup()
    for (const key of ['j', 'k']) {
      const { history, unmount } = renderApp({ path: '/desk' })
      const index = (): number => history.location.state.__TSR_index
      await card(PROPOSAL)
      const first = index()
      await user.keyboard(key)
      expect(await heading(PROPOSAL)).toBeInTheDocument()
      expect(index()).toBe(first + 1)
      unmount()
    }
  })
})
