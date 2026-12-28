import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import type { DeviceList } from '@/api/clientApi'
import { createQueryClient } from '@/api/queryClient'
import { I18nProvider } from '@/i18n'
import { createMockNode } from '@/mock/node'
import { ApprovalSteps } from './ApprovalSteps'

const PUBLIC_KEY = 'B'.repeat(43) + '='
const laptop = { id: 'd-aaaaaaaaaaaa', label: 'Laptop', publicKey: 'A'.repeat(43) + '=', addedAt: '2026-11-24T12:00:00Z' }
// One org has a device to approve from, the other has none, so the steps name the orgs.
const list = (orgWithDevice: string, orgWithout: string): DeviceList => ({ orgs: [{ org: orgWithDevice, devices: [laptop] }, { org: orgWithout, devices: [] }], requests: [] }) as unknown as DeviceList

function steps(of: DeviceList, handle: (request: Request) => Promise<Response>, locale: 'en' | 'ja' = 'en') {
  return render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={createApiClient(handle)}>
        <I18nProvider initial={locale}>
          <ApprovalSteps list={of} publicKey={PUBLIC_KEY} code="0123-4567-89ab" />
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
}

const node = createMockNode({ moreOrgs: true })
const failure = (request: Request) => Promise.resolve(new URL(request.url).pathname === '/api/me' ? new Response(JSON.stringify({ error: 'down' }), { status: 503 }) : new Response('{}', { status: 500 }))

const phone = { id: 'd-pppppppppppp', label: 'Phone', publicKey: 'P'.repeat(43) + '=', addedAt: '2026-11-24T12:00:00Z', custody: 'hardware' }
const browser = { ...laptop, custody: 'browser' }
/** acme has `approver`, lab has none: the steps for lab's first device. */
const firstIn = (approver: object): DeviceList => ({ orgs: [{ org: 'acme', devices: [approver] }, { org: 'lab', devices: [] }], requests: [] }) as unknown as DeviceList
/** The mock node, with `/api/about` and `/api/me` changed by `edit`. */
const editing = (edit: { capabilities?: (all: string[]) => string[]; isRoot?: boolean }) => async (request: Request): Promise<Response> => {
  const answer = await node.handle(request)
  const path = new URL(request.url).pathname
  if (path === '/api/about' && edit.capabilities !== undefined) {
    const about = (await answer.json()) as { capabilities: string[] }
    return Response.json({ ...about, capabilities: edit.capabilities(about.capabilities) })
  }
  if (path === '/api/me' && edit.isRoot !== undefined) {
    const me = (await answer.json()) as { orgs: { isRoot: boolean }[] }
    return Response.json({ ...me, orgs: me.orgs.map((org) => ({ ...org, isRoot: edit.isRoot })) })
  }
  return answer
}

const withFirst = (all: string[]) => [...all, 'firstDeviceApproval']
/** The mock node as a node that offers `firstDeviceApproval` (the mock serves no `/api/devices/first`, which only a phone calls). */
const offering = editing({ capabilities: withFirst })

describe('the ways to approve a first device', () => {
  it('name the phone that can approve it, and which org’s root key writes it, with the node’s machine as the other way', async () => {
    steps(firstIn(phone), offering)
    expect(await screen.findByText(/^In Lab: Approve it from Phone, whose key is kept in hardware: .* adds it to Lab with your account key, and the root key of Lab writes it\./)).toBeInTheDocument()
    expect(screen.getByText('Or approve it on the machine that runs this node. In a terminal there, run:')).toBeInTheDocument()
    expect(screen.queryByText(/You have no device yet/)).not.toBeInTheDocument()
  })

  it('say of the node’s command only how to confirm it, never that the machine is the only way, when a phone can approve', async () => {
    steps({ ...firstIn(phone), node: { command: '/usr/local/bin/agency device-add' } } as unknown as DeviceList, offering, 'ja')
    expect(await screen.findByText('/usr/local/bin/agency device-add')).toBeInTheDocument()
    expect(screen.getByText(/^Lab では: Phone（Face ID などで守られた鍵）で Agency を開き/)).toBeInTheDocument()
    expect(screen.getByText('コードが表示されます。このブラウザの照合コードと同じなら、そこで確認してください。')).toBeInTheDocument()
    expect(screen.queryByText(/このマシンでだけできます/)).not.toBeInTheDocument()
  })

  it.each([
    ['en', /the one above/],
    ['ja', /上のコード/],
  ] as const)('name the code to compare on the node’s step, not its place, and have it between every picture, whose code is an example, and that step (%s)', async (locale, place) => {
    for (const of of [list('acme', 'lab'), firstIn(phone)]) {
      const { container, unmount } = steps(of, offering, locale)
      // The node's step comes with the node's answers, and the picture is loaded.
      const [command, examples] = await waitFor(() => {
        const found = [container.querySelector<HTMLElement>('.signers-command'), [...container.querySelectorAll('.ap-code')]] as const
        expect(found[0]).not.toBeNull()
        expect(found[1].length).toBeGreaterThan(0)
        return [found[0]!, found[1]] as const
      })
      const code = screen.getByText('0123-4567-89ab')
      expect(code.compareDocumentPosition(command)).toBe(Node.DOCUMENT_POSITION_FOLLOWING)
      for (const example of examples) expect(example.compareDocumentPosition(code)).toBe(Node.DOCUMENT_POSITION_FOLLOWING)
      expect(command.parentElement).not.toHaveTextContent(place)
      expect(command.parentElement).toHaveTextContent(locale === 'en' ? /pairing code of this device/ : /このブラウザの照合コード|このノード用のコマンド/)
      unmount()
    }
  })

  it('name no phone for a key kept in a browser, nor toward a node that does not offer it, nor for an org whose root key is elsewhere', async () => {
    const cases = [
      { name: 'a browser key', of: firstIn(browser), handle: offering },
      { name: 'no capability', of: firstIn(phone), handle: (request: Request) => node.handle(request) },
      { name: 'root elsewhere', of: firstIn(phone), handle: editing({ capabilities: withFirst, isRoot: false }) },
    ]
    for (const { name, of, handle } of cases) {
      const { unmount } = steps(of, handle)
      expect(await screen.findByText(/^In Lab: You have no device yet/), name).toBeInTheDocument()
      expect(screen.queryByText(/whose key is kept in hardware/), name).not.toBeInTheDocument()
      unmount()
    }
  })
})

describe('what the steps ask of the node', () => {
  /** The paths `handle` was asked for, and the handler that records them. */
  const recording = (handle: (request: Request) => Promise<Response>) => {
    const paths: string[] = []
    return { paths, handle: (request: Request) => { paths.push(new URL(request.url).pathname); return handle(request) } }
  }

  it('never ask what the node offers when no phone could approve: a browser key, or an org whose root key is elsewhere, as a guest’s are', async () => {
    for (const { name, of, handle } of [
      { name: 'a browser key', of: firstIn(browser), handle: offering },
      { name: 'root elsewhere', of: firstIn(phone), handle: editing({ capabilities: withFirst, isRoot: false }) },
    ]) {
      const asked = recording(handle)
      const { unmount } = steps(of, asked.handle)
      expect(await screen.findByText(/^In Lab: You have no device yet/), name).toBeInTheDocument()
      expect(asked.paths, name).not.toContain('/api/about')
      unmount()
    }
  })

  it('ask what the node offers when a phone could approve', async () => {
    const asked = recording(offering)
    steps(firstIn(phone), asked.handle)
    expect(await screen.findByText(/whose key is kept in hardware/)).toBeInTheDocument()
    expect(asked.paths).toContain('/api/about')
  })
})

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

  it('name an org by its id while the account is not read, and say no way for a first device until the node has said what it offers', async () => {
    steps(list('acme', 'lab'), failure)
    expect(await screen.findByText(/^In acme: Approve it from one of your devices: Laptop\./)).toBeInTheDocument()
    expect(screen.queryByText(/You have no device yet/)).not.toBeInTheDocument()
    expect(screen.queryByText(/approve it on the machine/i)).not.toBeInTheDocument()
  })

  it('name an org by its id when the account could not be read, and then give the node’s machine as the way', async () => {
    const refused = () => Promise.resolve(new Response(JSON.stringify({ error: 'no' }), { status: 404 }))
    steps(list('acme', 'lab'), refused)
    expect(await screen.findByText(/^In lab: You have no device yet/)).toBeInTheDocument()
    expect(screen.getByText(/^In acme: Approve it from one of your devices: Laptop\./)).toBeInTheDocument()
    expect(screen.queryByText(/whose key is kept in hardware/)).not.toBeInTheDocument()
  })
})
