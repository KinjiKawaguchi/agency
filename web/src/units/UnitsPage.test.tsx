import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

describe('the units page', () => {
  it('draws the tree of the org’s units with their count, and opens the page of one in the address', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/units', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const tree = await screen.findByRole('group', { name: 'Tree of units' })
    const first = within(tree).getAllByRole('button', { name: /^(?!Fold|Open)/ })[0] as HTMLElement
    expect(screen.getByText(/^\d+ units?, \d+ members?$/)).toBeInTheDocument()
    await user.click(first)
    await waitFor(() => expect(history.location.pathname).toMatch(/^\/units\/[^/]+$/))
    expect(within(tree).getByRole('button', { current: true })).toHaveTextContent(first.textContent ?? '')
  })

  it('says the same in Japanese, with the owner’s words', async () => {
    renderApp({ path: '/units', locale: 'ja', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('group', { name: '単位の木' })).toBeInTheDocument()
    expect(screen.getByText(/^単位 \d+ つ、メンバー \d+ 人$/)).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1, name: '単位' })).toBeInTheDocument()
  })
})
