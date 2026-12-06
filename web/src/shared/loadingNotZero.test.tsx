import { act, screen, waitFor, within } from '@testing-library/react'
import { heldNode } from '../test/heldNode'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

// While the node has not answered, a screen shows that it is loading, never a value that looks like an answer
// (a 0, an empty list, "nothing to decide"): nobody could tell loading from really 0. Each test holds one read, looks
// at the screen, releases it, and looks again.

const TEAM_VIEW = /\/teams\/app\/view$/

const waiting = (main: HTMLElement): string => within(main).getByRole('link', { name: /Inbox/ }).textContent ?? ''

async function held(path: string, holds: ReadonlyArray<string | RegExp>, options: Parameters<typeof createTestNode>[0] = {}) {
  const node = createTestNode(options)
  const { client, release } = heldNode(node, holds)
  renderApp({ path, node, client, enrolled: true })
  return { release: (match?: string | RegExp) => act(() => release(match)) }
}

describe('a screen before the node has answered', () => {
  it('has a placeholder for the count on the Inbox tab, then the number', async () => {
    const { release } = await held('/org', [TEAM_VIEW])
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await waitFor(() => expect(main.querySelector('.nav-count.skeleton-count')).not.toBeNull())
    expect(waiting(main)).toBe('Inbox')
    expect(document.title).toBe('Agency')
    await release()
    await waitFor(() => expect(waiting(main)).toMatch(/Inbox\d+/))
    expect(main.querySelector('.skeleton-count')).toBeNull()
    expect(document.title).toMatch(/^\(\d+\) /)
  })

  it('does not say how many requests there are, or that there are none, until the teams have answered', async () => {
    const { release } = await held('/desk', [TEAM_VIEW])
    await screen.findByRole('heading', { level: 1, name: 'Inbox' })
    // Until the teams answer, the list is a shape: no group heading with a count, no sentence of the totals, and no "none".
    await waitFor(() => expect(document.querySelector('.inbox-card-shape')).not.toBeNull())
    expect(document.querySelector('.inbox-group-head')).toBeNull()
    expect(screen.queryByText(/^Requests for you/)).not.toBeInTheDocument()
    expect(screen.queryByText('No requests')).not.toBeInTheDocument()
    await release()
    await waitFor(() => expect(document.querySelector('.inbox-group-head .count')?.textContent).toMatch(/^\d+$/))
    expect(screen.queryByText(/^Requests for you/)).not.toBeInTheDocument()
  })

  it('has the shape of the open request, with no word of it, before the teams have answered', async () => {
    const { release } = await held('/desk', [TEAM_VIEW])
    const shape = await waitFor(() => {
      const found = document.querySelector('.inbox-item-shape')
      if (found === null) throw new Error('no shape of the open request yet')
      return found
    })
    expect(shape.querySelectorAll('.skeleton').length).toBeGreaterThan(5)
    // Nothing is said of a request that has not been given: no title, no option, no button.
    expect(shape.textContent?.trim()).toBe('Reading the requests.')
    expect(shape.querySelector('button')).toBeNull()
    await release()
    expect(await screen.findByRole('article')).toBeInTheDocument()
    expect(document.querySelector('.inbox-item-shape')).toBeNull()
  })

  it('has a placeholder, not an empty list, for the decisions made lately', async () => {
    const { release } = await held('/desk', ['/api/decisions'])
    await screen.findByRole('navigation', { name: 'Main menu' })
    // The list has its cards (the teams answered), so the only placeholder box left is the one of the decisions.
    await screen.findAllByRole('listbox')
    expect(screen.queryByRole('region', { name: /Recent decisions/ })).not.toBeInTheDocument()
    await waitFor(() => expect(document.querySelectorAll('[aria-busy="true"] .skeleton.box').length).toBe(1))
    await release()
    expect(await screen.findByRole('region', { name: /Recent decisions/ })).toBeInTheDocument()
  })

  it('does not say the org has no plan for a team while its definition is read', async () => {
    const { release } = await held('/evaluation', [/^\/api\/orgs\/acme$/], { evaluation: true })
    await screen.findByText(/Where does the effort go|effort/i)
    await waitFor(() => expect(document.querySelector('.ev-team .card .skeleton')).not.toBeNull())
    expect(screen.queryByText(/stated no plan/)).not.toBeInTheDocument()
    await release()
    await waitFor(() => expect(document.querySelector('.ev-team .card .skeleton')).toBeNull())
  })

  it('has a placeholder for a team of the costs page that has not answered', async () => {
    const { release } = await held('/costs', [TEAM_VIEW])
    await screen.findByRole('heading', { level: 1 })
    await waitFor(() => expect(document.querySelector('[aria-busy="true"] .skeleton.box')).not.toBeNull())
    await release()
    await waitFor(() => expect(document.querySelector('[aria-busy="true"] .skeleton.box')).toBeNull())
  })

  it('draws no head of counts, so no 0 agents and no 0 waiting, on the talk list until the node has given the list, then the numbers', async () => {
    const { release } = await held('/talk', [/\/api\/conversations$/], { conversations: true })
    await waitFor(() => expect(document.querySelector('.talk-list-pane [aria-busy="true"] .skeleton')).not.toBeNull())
    expect(document.querySelector('.talk-counts')).toBeNull()
    expect(screen.queryByText(/\d+ agents?|waiting for a reply/)).not.toBeInTheDocument()
    expect(screen.queryByText('Nothing written yet')).not.toBeInTheDocument()
    await release()
    await waitFor(() => expect(document.querySelector('.talk-counts')).not.toBeNull())
    expect(document.querySelector('.talk-list-pane .skeleton')).toBeNull()
    expect(screen.getByText('3 agents')).toBeInTheDocument()
  })
})

