import { screen } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

// "Open a request from the list." points at the list, so it is only there beside a list that has answered with a request. Beside an empty list, a list still being read or
// a list that could not be read, the pane stays blank: the list says why. (The words are the web's catalog, which the desktop reads.)

const LINE = 'Open a request from the list.'
const TENTH = [100, 200, 400, 800, 1500]

describe('the pane beside the inbox list', () => {
  it('is not there, nor the line, while no request is picked from the list', async () => {
    renderApp({ path: '/desk' })
    expect(await screen.findByRole('option', { name: /Add a second frontend agent/ })).toBeInTheDocument()
    expect(screen.queryByText(LINE)).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: 'Add a second frontend agent' })).not.toBeInTheDocument()
  })

  it('is blank beside an empty list, which says there is none', async () => {
    renderApp({ path: '/desk', nothingWaiting: true, earlierDecisions: false })
    expect(await screen.findByText('No request needs your reply.')).toBeInTheDocument()
    expect(screen.queryByText(LINE)).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2 })).not.toBeInTheDocument()
  })

  it('is blank while the list is read, which is the skeleton', async () => {
    renderApp({ path: '/desk' })
    expect(screen.queryByText(LINE)).not.toBeInTheDocument()
    await screen.findByRole('option', { name: /Add a second frontend agent/ })
  })

  it('is blank beside a list that could not be read, which says so', async () => {
    const node = createTestNode()
    const client = createApiClient(async (request) => {
      if (/\/teams\/[^/]+\/view$/.test(new URL(request.url, 'http://mock.local').pathname)) return new Response(JSON.stringify({ error: 'The team is not ready.' }), { status: 503, headers: { 'content-type': 'application/json' } })
      return node.handle(request)
    })
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: TENTH })
    expect(await screen.findByText('The node could not answer just now. Try again in a moment.', { selector: '.load-failed p' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByText(LINE)).not.toBeInTheDocument()
    expect(screen.queryByRole('article')).not.toBeInTheDocument()
  })
})
