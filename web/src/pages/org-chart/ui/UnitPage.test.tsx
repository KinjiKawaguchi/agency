import { act, cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { lazy, useEffect, useState } from 'react'
import { TAB_VIEWS } from './tabs'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// The tests put views of their own in the registry the real tabs are registered in; each leaves it as the tabs registered it, whatever the order the tests run in.
const REGISTERED = { ...TAB_VIEWS }
afterEach(() => {
  for (const tab of Object.keys(TAB_VIEWS) as Array<keyof typeof TAB_VIEWS>) delete TAB_VIEWS[tab]
  Object.assign(TAB_VIEWS, REGISTERED)
})

const open = (path: string, locale: 'en' | 'ja' = 'en') => renderApp({ path, locale, node: createTestNode({ chart: 'sample', tickets: true, outcomes: true, budget: true }), enrolled: true })
const tabs = async (): Promise<HTMLElement> => screen.findByRole('navigation', { name: 'Pages of Development' })

/** The one the page's head names as answering for the unit. */
const headOf = (): HTMLElement | null => document.querySelector('.unit-head .unit-answers')

describe('the page of a unit', () => {
  it('names the unit and its head, and has the three tabs in order, the first one shown when the address names none', async () => {
    open('/org/acme/dev')
    expect(await screen.findByRole('heading', { level: 2, name: 'Development' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Head: Development lead' })).toBe(headOf())
    expect(headOf()).toHaveTextContent('Development leadHead')
    const links = within(await tabs()).getAllByRole('link')
    expect(links.map((link) => link.textContent)).toEqual(['Tasks', 'Budget', 'Targets'])
    expect(links.filter((link) => link.getAttribute('aria-current') === 'page').map((link) => link.textContent)).toEqual(['Tasks'])
  })

  it('leaves the tabs out that the node does not give the viewer, and the address that names one goes to the first that is', async () => {
    const { history } = renderApp({ path: '/org/acme/dev?tab=tasks', node: createTestNode({ chart: 'sample', budget: true }), enrolled: true })
    const links = within(await tabs()).getAllByRole('link').map((link) => link.textContent)
    expect(links).toEqual(['Budget', 'Targets'])
    await waitFor(() => expect(history.location.search).toContain('tab=budget'))
  })

  it('leaves the budget tab out where the node gives neither the spend nor the funding', async () => {
    const { history } = renderApp({ path: '/org/acme/dev?tab=budget', node: createTestNode({ chart: 'sample', tickets: true, outcomes: true }), enrolled: true })
    const links = within(await tabs()).getAllByRole('link').map((link) => link.textContent)
    expect(links).toEqual(['Tasks', 'Targets'])
    await waitFor(() => expect(history.location.search).toContain('tab=tasks'))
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

  it('leads the address of the outcomes, which were a tab of their own, to the targets', async () => {
    open('/org/acme/dev?tab=results')
    expect(within(await tabs()).getByRole('link', { name: 'Targets' })).toHaveAttribute('aria-current', 'page')
    expect(await screen.findByRole('region', { name: 'KPIs' })).toBeInTheDocument()
  })

  it('marks the targets of a unit the node says a rule of a plugin is not kept in, and of no other', async () => {
    const node = () => createTestNode({ chart: 'sample', plugins: 'sample', orgAttachments: 'sample' })
    renderApp({ path: '/org/acme/app', node: node(), enrolled: true })
    const nav = await screen.findByRole('navigation', { name: 'Pages of App' })
    expect(await within(nav).findByRole('img', { name: 'A rule is not kept' })).toHaveAttribute('title', 'A rule of a plugin is not kept')
    cleanup()
    renderApp({ path: '/org/acme/dev', node: node(), enrolled: true })
    await waitFor(() => expect(document.querySelector('[data-unit="app"] .unit-broken')).not.toBeNull())
    expect(within(await tabs()).queryByRole('img', { name: 'A rule is not kept' })).not.toBeInTheDocument()
  })

  describe('the blocked work of the unit', () => {
    const blocked = () => screen.findByRole('region', { name: 'Blocked work' }, { timeout: 5000 })
    const openAt = (path: string, options: Parameters<typeof createTestNode>[0]) => renderApp({ path, node: createTestNode({ chart: 'sample', ...options }), enrolled: true })

    it('stands over the tasks with the reason, since when and who holds it, and on no other tab', async () => {
      openAt('/org/acme/app', { tickets: true })
      const part = await blocked()
      expect(within(part).getByText('Remove the old export format')).toBeInTheDocument()
      expect(within(part).getByText(/Needs a decision since Nov 23/)).toBeInTheDocument()
      expect(within(part).getAllByText(/Unassigned/).length).toBeGreaterThan(0)
      await userEvent.click(within(await screen.findByRole('navigation', { name: 'Pages of App' })).getByRole('link', { name: 'Targets' }))
      await waitFor(() => expect(screen.queryByRole('region', { name: 'Blocked work' })).not.toBeInTheDocument())
    })

    it('is where the old address of the state leads, also for a viewer who has no tasks', async () => {
      openAt('/org/acme/app?tab=state', { tickets: true })
      await blocked()
      expect(screen.getByRole('link', { name: 'Tasks' })).toHaveAttribute('aria-current', 'page')
      cleanup()
      openAt('/org/acme/app?tab=state', {})
      await blocked()
      expect(screen.queryByRole('link', { name: 'Tasks' })).not.toBeInTheDocument()
      expect(screen.getByRole('link', { name: 'Targets' })).toHaveAttribute('aria-current', 'page')
    })

    it('is not there for a unit with no team under it', async () => {
      openAt('/org/acme/studio', {})
      await screen.findByRole('heading', { level: 3, name: 'Targets' }, { timeout: 5000 })
      await new Promise((resolve) => setTimeout(resolve, 100))
      expect(screen.queryByRole('region', { name: 'Blocked work' })).not.toBeInTheDocument()
    })
  })

  it('takes a tab that does not exist for the first', async () => {
    open('/org/acme/dev?tab=nowhere')
    expect(within(await tabs()).getByRole('link', { name: 'Tasks' })).toHaveAttribute('aria-current', 'page')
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
    await user.click(screen.getByRole('link', { name: 'Units' }))
    await waitFor(() => expect(history.location.pathname).toBe('/org/acme'))
    // With no unit open the tree has the page: nothing stands beside it.
    expect(document.querySelector('.units-detail')).toBeEmptyDOMElement()
  })

  it('says so when the unit is not in the org, and shows no tab', async () => {
    open('/org/acme/nowhere')
    expect(await screen.findByText('No such unit')).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: /^Pages of/ })).not.toBeInTheDocument()
  })

  it('names no head for a unit that has none', async () => {
    open('/org/acme/studio')
    expect(await screen.findByRole('heading', { level: 2, name: 'Studio' })).toBeInTheDocument()
    expect(headOf()).toBeNull()
  })

  it('says of a head who sits in another unit that they head this one too, and where they sit', async () => {
    open('/org/acme/web')
    expect(await screen.findByRole('heading', { level: 2, name: 'Web' })).toBeInTheDocument()
    expect(headOf()).toHaveTextContent('Development leadAlso')
    expect(within(headOf() as HTMLElement).getByTitle('Sits in Development, and is the head here too')).toBeInTheDocument()
  })

  it('says the tabs in Japanese, with the owner’s words', async () => {
    open('/org/acme/dev', 'ja')
    const nav = await screen.findByRole('navigation', { name: 'Developmentのページ' })
    expect(within(nav).getAllByRole('link').map((link) => link.textContent)).toEqual(['タスク', '予算', '目標'])
    expect(headOf()).toHaveTextContent('Development lead責任者')
  })

  it('draws the view a slice registered for the tab shown, in the frame, with the org, the chart and the unit, and an empty frame for a tab with none', async () => {
    TAB_VIEWS.tasks = { view: lazy(async () => ({ default: ({ unit, chart }) => <p>{`Tasks of ${unit} of ${chart.units.length} units`}</p> })) }
    open('/org/acme/dev?tab=tasks')
    const frame = await screen.findByRole('region', { name: 'Tasks' })
    expect(await within(frame).findByText(/^Tasks of dev of \d+ units$/)).toBeInTheDocument()
  })

  describe('what a tab needs of the viewer', () => {
    const view = lazy(async () => ({ default: () => <p>shown</p> }))
    const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 80))
    it('leaves a tab the viewer may not have out of the row, with nothing said of it', async () => {
      TAB_VIEWS.budget = { view, useAccess: () => 'none' }
      open('/org/acme/dev')
      const links = within(await tabs()).getAllByRole('link').map((link) => link.textContent)
      expect(links).toEqual(['Tasks', 'Targets'])
    })

    it('draws no row while an answer is awaited, and then the whole row in the order of the mock, so that no tab is put in among the others', async () => {
      TAB_VIEWS.budget = {
        view,
        useAccess: () => {
          const [access, setAccess] = useState<'loading' | 'available'>('loading')
          useEffect(() => {
            const timer = setTimeout(() => setAccess('available'), 40)
            return () => clearTimeout(timer)
          }, [])
          return access
        },
      }
      open('/org/acme/dev')
      await screen.findByRole('heading', { level: 2, name: 'Development' })
      expect(screen.queryByRole('navigation', { name: 'Pages of Development' })).not.toBeInTheDocument()
      expect(within(await tabs()).getAllByRole('link').map((link) => link.textContent)).toEqual(['Tasks', 'Budget', 'Targets'])
    })

    it('gives each tab’s access the org, the chart and the unit of the page, so that an access can depend on the unit', async () => {
      const seen: string[] = []
      TAB_VIEWS.budget = {
        view,
        useAccess: (props) => {
          seen.push(`${props.org}/${props.unit}/${props.chart.units.length > 0}`)
          return 'available'
        },
      }
      open('/org/acme/dev')
      await tabs()
      expect(seen.at(-1)).toBe('acme/dev/true')
    })

    it('keeps a tab whose read failed for another reason than a refusal, so that its frame can say what is the matter', async () => {
      TAB_VIEWS.budget = { view, useAccess: () => 'unknown' }
      open('/org/acme/dev')
      expect(within(await tabs()).getAllByRole('link').map((link) => link.textContent)).toEqual(['Tasks', 'Budget', 'Targets'])
    })

    it('does not leave the row a bar for good when an answer is slow: the tab is kept after a while', async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true })
      try {
        TAB_VIEWS.budget = { view, useAccess: () => 'loading' }
        open('/org/acme/dev')
        await screen.findByRole('heading', { level: 2, name: 'Development' })
        expect(screen.queryByRole('navigation', { name: 'Pages of Development' })).not.toBeInTheDocument()
        await act(async () => {
          await vi.advanceTimersByTimeAsync(6500)
        })
        expect(within(await tabs()).getByRole('link', { name: 'Budget' })).toBeInTheDocument()
      } finally {
        vi.useRealTimers()
      }
    })

    it('shows the first tab the viewer may have when the address names one they may not, and says so in the address, with no complaint', async () => {
      TAB_VIEWS.budget = { view, useAccess: () => 'none' }
      const { history } = open('/org/acme/dev?tab=budget')
      await tabs()
      await waitFor(() => expect(history.location.search).toContain('tab=tasks'))
      expect(within(await tabs()).getByRole('link', { name: 'Tasks' })).toHaveAttribute('aria-current', 'page')
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
      await settle()
      expect(screen.queryByText('shown')).not.toBeInTheDocument()
    })

    // A plain component, not a lazy one, so that a render of it, however brief, is counted: a lazy view would only be drawn once its module came.
    const counting = (): { drawn: () => number; view: typeof view } => {
      let renders = 0
      const Spy = () => {
        renders += 1
        return <p>spied</p>
      }
      return { drawn: () => renders, view: Spy as unknown as typeof view }
    }

    it('never draws the view of a tab the viewer may not have, not even for a moment before the address moves on', async () => {
      const spy = counting()
      TAB_VIEWS.budget = { view: spy.view, useAccess: () => 'none' }
      const { history } = open('/org/acme/dev?tab=budget')
      await tabs()
      await waitFor(() => expect(history.location.search).toContain('tab=tasks'))
      await settle()
      expect(spy.drawn()).toBe(0)
    })

    it('draws no view while an answer is awaited, so that a tab the viewer may not have asks nothing of the node', async () => {
      const spy = counting()
      TAB_VIEWS.budget = { view: spy.view, useAccess: () => 'loading' }
      open('/org/acme/dev?tab=budget')
      await screen.findByRole('heading', { level: 2, name: 'Development' })
      await settle()
      expect(screen.queryByRole('navigation', { name: 'Pages of Development' })).not.toBeInTheDocument()
      expect(spy.drawn()).toBe(0)
    })
  })
})
