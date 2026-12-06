import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import type { DeviceList } from '../api/clientApi'
import { createQueryClient } from '../app/queryClient'
import { I18nProvider } from '../i18n'
import { createMockNode } from '../mock/node'
import { ApprovalSteps } from './ApprovalSteps'

const PUBLIC_KEY = 'B'.repeat(43) + '='
const laptop = { id: 'd-aaaaaaaaaaaa', label: 'Laptop', publicKey: 'A'.repeat(43) + '=', addedAt: '2026-11-24T12:00:00Z' }
// One org has a device to approve from, the other has none, so the steps name the orgs.
const list = (orgWithDevice: string, orgWithout: string): DeviceList => ({ orgs: [{ org: orgWithDevice, devices: [laptop] }, { org: orgWithout, devices: [] }], requests: [] }) as unknown as DeviceList

function steps(of: DeviceList, handle: (request: Request) => Promise<Response>) {
  return render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={createApiClient(handle)}>
        <I18nProvider initial="en">
          <ApprovalSteps list={of} publicKey={PUBLIC_KEY} />
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
}

const node = createMockNode({ moreOrgs: true })
const failure = (request: Request) => Promise.resolve(new URL(request.url).pathname === '/api/me' ? new Response(JSON.stringify({ error: 'down' }), { status: 503 }) : new Response('{}', { status: 500 }))

describe('the steps to approve a device, in each org', () => {
  it('name an org by the label the node gives it', async () => {
    steps(list('acme', 'lab'), (request) => node.handle(request))
    expect(await screen.findByText(/^In Acme: Approve it from one of your devices: Laptop\./)).toBeInTheDocument()
    expect(screen.getByText(/^In Lab: You have no device yet/)).toBeInTheDocument()
  })

  it('name an org by its id when the node does not list it among the account’s', async () => {
    steps(list('acme', 'elsewhere'), (request) => node.handle(request))
    expect(await screen.findByText(/^In Acme: /)).toBeInTheDocument()
    expect(screen.getByText(/^In elsewhere: You have no device yet/)).toBeInTheDocument()
  })

  it('name an org by its id while the account is not read, and when it could not be', async () => {
    steps(list('acme', 'lab'), failure)
    expect(await screen.findByText(/^In acme: Approve it from one of your devices: Laptop\./)).toBeInTheDocument()
    expect(screen.getByText(/^In lab: You have no device yet/)).toBeInTheDocument()
  })
})
