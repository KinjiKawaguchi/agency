import sample from '../../../../../testdata/client/tickets.json' with { type: 'json' }
import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import type { OrgChart } from '../../../api/clientApi'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { createQueryClient } from '../../../app/queryClient'
import { createMockNode } from '../../../mock/node'
import { useTasksAccess } from './useTasksAccess'

const chart: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, members: [], units: [{ id: 'top', label: 'Top', holds: { people: 0, agents: 0 } }] }
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isTickets = (request: Request): boolean => new URL(request.url).pathname.endsWith('/tickets')

function Probe({ org }: { org: string }) {
  return <p data-testid="access">{useTasksAccess({ org, chart, unit: 'top' })}</p>
}

/** The access to the tasks tab on a node that lists the capability (or not, or hosts the viewer as a guest), answering the tickets read with `answer`; `asked` is the reads made. */
function access(answer: (request: Request) => Response, options: Parameters<typeof createMockNode>[0] = { tickets: true, moreOrgs: false }, org = 'acme') {
  window.localStorage.clear()
  const node = createMockNode(options)
  const asked: Request[] = []
  const client = createApiClient(async (request) => {
    if (!isTickets(request)) return node.handle(request)
    asked.push(request)
    return answer(request)
  })
  render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <Probe org={org} />
      </ApiProvider>
    </QueryClientProvider>,
  )
  return { asked }
}

/** Long enough for a read that would be made again to be made: nothing waits on a timer that short, so a request that is not repeated by now is not coming. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 200))
const says = (status: string) => waitFor(() => expect(screen.getByTestId('access')).toHaveTextContent(new RegExp(`^${status}$`)))

describe('whether the viewer has the tasks tab of a unit', () => {
  it('has it when the node gives the org’s tickets to the viewer', async () => {
    access(() => json(sample))
    await says('available')
  })

  it.each([403, 404])('has none when the node answers %s, and the node is not asked again', async (status) => {
    const { asked } = access(() => json({ error: 'Only the owner reads it.' }, status))
    await says('none')
    await settle()
    expect(asked).toHaveLength(1)
  })

  it('has none for a member the node hosts, and nothing is asked of the node', async () => {
    const { asked } = access(() => json(sample), { tickets: true, moreOrgs: false, guest: { member: 'carol', label: 'Carol' } })
    await says('none')
    await settle()
    expect(asked).toHaveLength(0)
  })

  it('has none on a node that does not list the capability, and nothing is asked of it', async () => {
    const { asked } = access(() => json(sample), { moreOrgs: false })
    await says('none')
    await settle()
    expect(asked).toHaveLength(0)
  })

  it('has none for an org that is not one the viewer reads, though the node answers for their own', async () => {
    access(() => json(sample), { tickets: true, moreOrgs: false }, 'elsewhere')
    await says('none')
  })

  it('has none for its own org’s 403 even when another org of the viewer fails to read for another reason', async () => {
    const { asked } = access((request) => (new URL(request.url).pathname.includes('/orgs/acme/') ? json({ error: 'Only the owner reads it.' }, 403) : json({ error: 'The node is unavailable.' }, 503)), { tickets: true, moreOrgs: true })
    await says('none')
    expect(asked.length).toBeGreaterThanOrEqual(2)
  })

  it('keeps the tab for its own org’s failed read beside an org that reads: the tab’s frame says what is the matter', async () => {
    access((request) => (new URL(request.url).pathname.includes('/orgs/acme/') ? json({ error: 'The node is unavailable.' }, 503) : json({ ...sample, org: 'lab' })), { tickets: true, moreOrgs: true })
    await says('unknown')
  })
})
