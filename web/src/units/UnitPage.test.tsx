import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { lazy } from 'react'
import { TAB_VIEWS } from './tabs'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const open = (path: string, locale: 'en' | 'ja' = 'en') => renderApp({ path, locale, node: createTestNode({ chart: 'sample' }), enrolled: true })
const tabs = async (): Promise<HTMLElement> => screen.findByRole('navigation', { name: 'Pages of Development' })

describe('the page of a unit', () => {
  it('names the unit and its head, and has the five tabs in order, the first one shown when the address names none', async () => {
    open('/org/acme/dev')
    expect(await screen.findByRole('heading', { level: 2, name: 'Development' })).toBeInTheDocument()
    expect(screen.getByText('Head: Development lead')).toBeInTheDocument()
    const links = within(await tabs()).getAllByRole('link')
    expect(links.map((link) => link.textContent)).toEqual(['State', 'Tasks', 'Budget', 'Targets', 'Results'])
    expect(links.filter((link) => link.getAttribute('aria-current') === 'page').map((link) => link.textContent)).toEqual(['State'])
  })

  it('shows the tab the address names, and a tab chosen goes into the address and keeps the unit', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/dev?tab=budget')
    expect(within(await tabs()).getByRole('link', { name: 'Budget' })).toHaveAttribute('aria-current', 'page')
    await user.click(within(await tabs()).getByRole('link', { name: 'Tasks' }))
    await waitFor(() => expect(history.location.search).toContain('tab=tasks'))
    expect(history.location.pathname).toBe('/org/acme/dev')
    expect(within(await tabs()).getByRole('link', { name: 'Tasks' })).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('region', { name: 'Tasks' })).toBeInTheDocument()
  })

  it('takes a tab that does not exist for the first', async () => {
    open('/org/acme/dev?tab=nowhere')
    expect(within(await tabs()).getByRole('link', { name: 'State' })).toHaveAttribute('aria-current', 'page')
  })

  it('opens the page from the tree and keeps the tab on the next unit', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/dev?tab=tasks')
    await tabs()
    const tree = screen.getByRole('group', { name: 'Tree of units' })
    await user.click(screen.getByRole('button', { name: /^App$/ }))
    await waitFor(() => expect(history.location.pathname).toBe('/org/acme/app'))
    expect(history.location.search).toContain('tab=tasks')
    // The list is not drawn again for the next unit: it keeps its place and what is folded.
    expect(screen.getByRole('group', { name: 'Tree of units' })).toBe(tree)
  })

  it('goes back to the list from the page, which a wide screen does not need', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/dev')
    await tabs()
    await user.click(screen.getByRole('link', { name: '‹ Units' }))
    await waitFor(() => expect(history.location.pathname).toBe('/org/acme'))
    expect(screen.getByText('Choose a unit.')).toBeInTheDocument()
  })

  it('says so when the unit is not in the org, and shows no tab', async () => {
    open('/org/acme/nowhere')
    expect(await screen.findByText('No such unit')).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: /^Pages of/ })).not.toBeInTheDocument()
  })

  it('names no head for a unit that has none', async () => {
    open('/org/acme/studio')
    expect(await screen.findByRole('heading', { level: 2, name: 'Studio' })).toBeInTheDocument()
    expect(screen.queryByText(/^Head: /)).not.toBeInTheDocument()
  })

  it('says the tabs in Japanese, with the owner’s words', async () => {
    open('/org/acme/dev', 'ja')
    const nav = await screen.findByRole('navigation', { name: 'Developmentのページ' })
    expect(within(nav).getAllByRole('link').map((link) => link.textContent)).toEqual(['状態', 'タスク', '予算', '目標', '成果'])
    expect(screen.getByText('責任者: Development lead')).toBeInTheDocument()
  })

  it('draws the view a slice registered for the tab shown, in the frame, with the org, the chart and the unit, and an empty frame for a tab with none', async () => {
    const empty = open('/units/dev?tab=tasks')
    expect(await screen.findByRole('region', { name: 'Tasks' })).toBeEmptyDOMElement()
    empty.unmount()
    TAB_VIEWS.tasks = lazy(async () => ({ default: ({ unit, chart }) => <p>{`Tasks of ${unit} of ${chart.units.length} units`}</p> }))
    try {
      open('/org/acme/dev?tab=tasks')
      const frame = await screen.findByRole('region', { name: 'Tasks' })
      expect(await within(frame).findByText(/^Tasks of dev of \d+ units$/)).toBeInTheDocument()
    } finally {
      delete TAB_VIEWS.tasks
    }
  })

  it('has the action 「新しいタスク」 at the right end of the tabs for the unit whose page it is, and not for a unit with no team', async () => {
    renderApp({ path: '/org/acme/app', node: createTestNode({ chart: 'sample', tickets: true, createTicket: true }), enrolled: true })
    expect(await screen.findByRole('button', { name: 'New task' })).toBeInTheDocument()
    cleanup()
    renderApp({ path: '/org/acme/studio', node: createTestNode({ chart: 'sample', tickets: true, createTicket: true }), enrolled: true })
    await screen.findByRole('navigation', { name: /Pages of/ })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByRole('button', { name: 'New task' })).not.toBeInTheDocument()
  })
})
