import { act, waitFor } from '@testing-library/react'
import type { RouterHistory } from '@tanstack/react-router'
import type { OrgChart } from '../api/clientApi'
import { heldNode } from '../test/heldNode'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { topUnitOf } from './OldPageAddress'

const where = (history: RouterHistory): string => `${history.location.pathname}${history.location.search}`

describe('an address of a page the unit page took over', () => {
  it.each([
    ['/overview', 'state'],
    ['/people', 'state'],
    ['/live', 'state'],
    ['/tickets', 'tasks'],
    ['/outcomes', 'results'],
    ['/costs', 'budget'],
    ['/evaluation', 'state'],
  ])('%s opens the %s tab of the top unit of the account’s first org', async (path, tab) => {
    // A node that gives tasks and outcomes, so that every tab is the viewer's: a tab the viewer does not have would open at Status, whatever the address said.
    const { history } = renderApp({ path, node: createTestNode({ chart: 'sample', tickets: true, outcomes: true }), enrolled: true })
    await waitFor(() => expect(where(history)).toBe(`/org/acme/product?tab=${tab}`))
  })

  it('keeps the org the address names, and drops what the tab has no place for (the results page’s days)', async () => {
    const { history } = renderApp({ path: '/outcomes?org=acme&days=90', node: createTestNode({ chart: 'sample', moreOrgs: true }), enrolled: true })
    await waitFor(() => expect(where(history)).toBe('/org/acme/product?tab=results'))
  })

  describe('when the org screen has orgs chosen', () => {
    beforeEach(() => window.localStorage.clear())
    const node = () => createTestNode({ chart: 'sample', moreOrgs: true })

    it('opens the first org it shows, and the org the address names before it', async () => {
      window.localStorage.setItem('agency.orgs.chosen.alice.org', '["club","lab"]')
      const first = renderApp({ path: '/evaluation', node: node(), enrolled: true })
      await waitFor(() => expect(where(first.history)).toBe('/org/lab?tab=state'))
      first.unmount()
      const second = renderApp({ path: '/evaluation?org=acme', node: node(), enrolled: true })
      await waitFor(() => expect(where(second.history)).toBe('/org/acme/product?tab=state'))
    })

    it('does not read an org chosen on another screen', async () => {
      window.localStorage.setItem('agency.orgs.chosen.alice.inbox', '["lab"]')
      window.localStorage.setItem('agency.orgs.chosen.alice.talk', '["lab"]')
      const { history } = renderApp({ path: '/evaluation', node: node(), enrolled: true })
      await waitFor(() => expect(where(history)).toBe('/org/acme/product?tab=state'))
    })
  })

  it('opens the org’s tree at the tab when the org has more than one top unit, since no one unit is the whole org', async () => {
    const { history } = renderApp({ path: '/tickets?org=lab', node: createTestNode({ chart: 'sample', moreOrgs: true }), enrolled: true })
    await waitFor(() => expect(where(history)).toBe('/org/lab?tab=tasks'))
  })

  it('opens the org’s page at the tab when the node gives no chart, so that page says why', async () => {
    const { history } = renderApp({ path: '/overview', node: createTestNode(), enrolled: true })
    await waitFor(() => expect(where(history)).toBe('/org/acme?tab=state'))
  })

  it('goes nowhere while the account has not been read: the first org is not known yet, and the tree is not the answer', async () => {
    const node = createTestNode({ chart: 'sample' })
    const { client, release } = heldNode(node, ['/api/me'])
    const { history } = renderApp({ path: '/overview', node, client, enrolled: true })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(where(history)).toBe('/overview')
    await act(() => release())
    await waitFor(() => expect(where(history)).toBe('/org/acme/product?tab=state'))
  })

  it('takes the place of the old address in the history, so that going back does not open it again', async () => {
    const { history } = renderApp({ path: '/live', node: createTestNode({ chart: 'sample' }), enrolled: true })
    await waitFor(() => expect(history.location.pathname).toBe('/org/acme/product'))
    expect(history.length).toBe(1)
  })
})

describe('the top unit of a chart', () => {
  const chart = (units: OrgChart['units']): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, head: 'alice', units, members: [] })
  const unit = (id: string, parent?: string): OrgChart['units'][number] => ({ id, label: id, head: undefined, holds: { people: 0, agents: 0 }, waiting: 0, ...(parent === undefined ? {} : { parent }) }) as OrgChart['units'][number]

  it('is the one unit with no parent', () => {
    expect(topUnitOf(chart([unit('dev', 'product'), unit('product'), unit('app', 'dev')]))).toBe('product')
  })

  it('is a unit whose parent the chart does not have, as the tree draws it', () => {
    expect(topUnitOf(chart([unit('dev', 'gone'), unit('app', 'dev')]))).toBe('dev')
  })

  it('is none when two units are at the top, or the chart has none', () => {
    expect(topUnitOf(chart([unit('research'), unit('notebook')]))).toBeUndefined()
    expect(topUnitOf(chart([unit('research'), unit('notebook', 'elsewhere')]))).toBeUndefined()
    expect(topUnitOf(chart([]))).toBeUndefined()
  })
})
