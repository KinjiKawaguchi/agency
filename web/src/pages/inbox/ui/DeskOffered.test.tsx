import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { TeamView } from '@/api/teamview'
import { openItems } from '@/entities/request'
import { openDecide, showOthers } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { teamOf, withRequestFor } from '@/test/views'
import { warmInbox } from '@/test/warmPages'
import { filterTree } from './list/narrow/menus'

beforeAll(() => Promise.all([warmInbox(), filterTree.load()]))

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const OTHERS = 'Should the nightly export include archived projects?'
const OTHERS_PATH = '/desk?item=acme%3Aapp%3Ar-20261124-120000-e5f6'
const EMPTY = 'No request needs your reply.'

/** The sample with only the requests of these titles, and one more that waits for another member. */
const viewWith = (...own: readonly string[]): TeamView => {
  const view = withRequestFor('frontend')
  return { ...view, requests: view.requests.filter((request) => request.title === OTHERS || own.includes(request.title)) }
}
const openTitle = () => screen.queryByRole('article')?.querySelector('h2')?.textContent
const settled = () => new Promise((resolve) => setTimeout(resolve, 100))

describe('what the page opens by itself while the filter leaves out what waits for another member', () => {
  it('is nothing, also once the filter lists the others, until one of them is picked', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', view: viewWith() })
    expect(await screen.findByText(EMPTY)).toBeInTheDocument()
    await settled()
    expect(screen.queryByRole('article')).toBeNull()
    await showOthers()
    const row = await screen.findByRole('option', { name: (name) => name.includes(OTHERS) })
    await settled()
    expect(screen.queryByRole('article')).toBeNull()
    await user.click(row)
    await waitFor(() => expect(openTitle()).toBe(OTHERS))
    expect(screen.getByRole('option', { selected: true })).toHaveTextContent(OTHERS)
  })

  it('is nothing for the keys that go through the list either', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', view: viewWith() })
    await screen.findByText(EMPTY)
    await user.keyboard('j')
    await user.keyboard('k')
    await settled()
    expect(screen.queryByRole('article')).toBeNull()
  })

  it('is one of the viewer’s own after the last of them was decided, while more of them wait', async () => {
    const user = userEvent.setup()
    const view = withRequestFor('frontend')
    const own = openItems([teamOf(view)]).filter((item) => item.isMine)
    expect(own.at(-1)?.request.title).toBe(QUESTION)
    const { node } = renderApp({ path: `/desk?item=${encodeURIComponent(own.at(-1)?.key ?? '')}`, view })
    const box = await openDecide(QUESTION)
    await user.click(box.getByRole('checkbox', { name: /SQLite/ }))
    await user.click(box.getByRole('button', { name: /SQLite/ }))
    await waitFor(() => expect(openTitle()).toBe(own.at(-2)?.request.title))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
  })

  it('is nothing after the last one was decided, though it was opened by its key: nobody is told that it is not there', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: '/desk?item=acme%3Aapp%3Ar-20261124-113000-c3d4', view: viewWith(PROPOSAL) })
    const box = await openDecide(PROPOSAL)
    await user.click(box.getByRole('checkbox', { name: /Approve/ }))
    await user.click(box.getByRole('button', { name: /^Decide with/ }))
    expect(await screen.findByText(EMPTY)).toBeInTheDocument()
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await settled()
    expect(screen.queryByRole('article')).toBeNull()
    expect(screen.queryByText(/is not in the inbox/)).toBeNull()
  })

  it('is still what a link names, though the list leaves it out', async () => {
    renderApp({ path: OTHERS_PATH, view: withRequestFor('frontend') })
    await waitFor(() => expect(openTitle()).toBe(OTHERS))
    expect(screen.queryByRole('option', { name: new RegExp('nightly export') })).toBeNull()
    expect(screen.queryByRole('option', { selected: true })).toBeNull()
  })
})
