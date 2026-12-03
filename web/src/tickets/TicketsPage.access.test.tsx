import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { currentQueryClient, refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

function show(org: string | undefined, statusOf: (org: string) => number) {
  const node = createTestNode({ tickets: true, moreOrgs: true })
  const client = createApiClient(async (request) => {
    const match = /^\/api\/orgs\/([^/]+)\/tickets$/.exec(new URL(request.url).pathname)
    if (match === null) return node.handle(request)
    const status = statusOf(match[1]!)
    return status === 200 ? node.handle(request) : new Response(JSON.stringify({ error: `failure ${status}` }), { status })
  })
  return renderApp({ path: org === undefined ? '/tickets' : `/tickets?org=${org}`, node, client, enrolled: true })
}

describe('the selected org’s tickets access', () => {
  it.each([403, 404])('keeps a %s org quiet and names only the org whose read failed', async (status) => {
    show('acme', (org) => org === 'lab' ? 503 : status)
    const lab = await screen.findByRole('region', { name: 'Lab' })
    expect(within(lab).getByRole('heading', { name: 'Lab' })).toBeInTheDocument()
    expect(await within(lab).findByRole('alert')).toHaveTextContent(/^The node could not answer just now\. Try again in a moment\.$/)
    expect(screen.queryByText(`failure ${status}`, { exact: false })).not.toBeInTheDocument()
    expect(screen.queryByText(/is not one whose tickets/)).not.toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Acme' })).not.toBeInTheDocument()
    expect(screen.queryByRole('option', { name: 'Acme' })).not.toBeInTheDocument()
  })

  it('shows the requested org’s failure even when another org answered, and lets the viewer switch', async () => {
    const { history } = show('lab', (org) => org === 'acme' ? 200 : 503)
    expect(await within(await screen.findByRole('region', { name: 'Lab' })).findByRole('alert')).toHaveTextContent(/^The node could not answer just now\. Try again in a moment\.$/)
    expect(screen.queryByText('Sign in with a passkey')).not.toBeInTheDocument()
    fireEvent.change(screen.getByRole('combobox'), { target: { value: 'acme' } })
    expect(await screen.findByText('Sign in with a passkey')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(history.location.search).toContain('org=acme')
    fireEvent.change(screen.getByRole('combobox'), { target: { value: 'lab' } })
    expect(await screen.findByRole('alert')).toHaveTextContent(/^The node could not answer just now\. Try again in a moment\.$/)
  })

  it('chooses a readable org by default without showing another org’s failure', async () => {
    show(undefined, (org) => org === 'acme' ? 200 : 503)
    expect(await screen.findByText('Sign in with a passkey')).toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('option', { name: 'Lab' })).toBeInTheDocument())
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it.each([403, 404])('removes the selected org’s content quietly after a later %s', async (status) => {
    let denied = false
    show('acme', (org) => org === 'acme' && !denied ? 200 : status)
    expect(await screen.findByText('Sign in with a passkey')).toBeInTheDocument()
    denied = true
    await refreshQueries(['tickets'])
    await waitFor(() => expect(screen.queryByText('Sign in with a passkey')).not.toBeInTheDocument())
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.queryByText(/is not one whose tickets/)).not.toBeInTheDocument()
  })
})

it('keeps a selected pending org visible while another org has answered', async () => {
  const node = createTestNode({ tickets: true, moreOrgs: true })
  let release: ((response: Response) => void) | undefined
  const pending = new Promise<Response>((resolve) => { release = resolve })
  const client = createApiClient((request) => new URL(request.url).pathname === '/api/orgs/lab/tickets' ? pending : node.handle(request))
  renderApp({ path: '/tickets?org=lab', node, client, enrolled: true })
  const lab = await screen.findByRole('region', { name: 'Lab' })
  expect(within(lab).getByRole('status')).toBeInTheDocument()
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  expect(screen.queryByText('Sign in with a passkey')).not.toBeInTheDocument()
  await act(async () => { release!(new Response(JSON.stringify({ error: 'lab failed' }), { status: 403 })) })
  expect(await screen.findByText('Sign in with a passkey')).toBeInTheDocument()
  expect(screen.queryByText('lab failed', { exact: false })).not.toBeInTheDocument()
})

it.each([403, 404])('renders no tickets page when every org initially answers %s', async (status) => {
  show(undefined, () => status)
  await waitFor(() => expect(currentQueryClient().getQueryCache()
    .findAll({ queryKey: ['tickets'] }).map((query) => query.state.status)).toEqual(['error', 'error', 'error']))
  const main = screen.getByRole('main')
  await waitFor(() => expect(within(main).queryByRole('status')).not.toBeInTheDocument())
  expect(within(main).queryByRole('heading')).not.toBeInTheDocument()
  expect(within(main).queryByRole('alert')).not.toBeInTheDocument()
  expect(within(main).queryByRole('combobox')).not.toBeInTheDocument()
  expect(within(main).queryByText('This node does not report tickets yet.')).not.toBeInTheDocument()
  expect(within(main).queryByText(/failure/)).not.toBeInTheDocument()
})
