import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactNode } from 'react'
import { createApiClient } from '../../api/client'
import { ApiProvider } from '../../api/context'
import { createQueryClient } from '../../app/queryClient'
import { KeyStoreProvider } from '../../device/context'
import { DeviceKeyProvider } from '../../device/useDeviceKey'
import { I18nProvider } from '../../i18n'
import { memoryKeyStore } from '../../test/render'
import { createTestNode } from '../../test/testDevice'
import type { SettingsContext } from '../row'
import { browsersRow } from './browsers'
import { membersRow } from './members'
import { nodeRow } from './node'
import { speedRow } from './speed'

type Node = ReturnType<typeof createTestNode>
type Answer = (request: Request) => Response | Promise<Response> | undefined

const failure = (status: number) => new Response(JSON.stringify({ error: `failure ${status}` }), { status })
const hang = () => new Promise<Response>(() => {})
const pathOf = (request: Request) => new URL(request.url, 'http://mock.local').pathname
const UNREADABLE = 'Could not be read'
const context: SettingsContext = { isMember: true, org: undefined, webPush: undefined as never }

/** What a part of the settings draws on the node, which answers as `answer` says where it names a read and as the mock does elsewhere. */
function show(node: Node, answer: Answer, part: ReactNode) {
  const client = createApiClient(async (request) => (await answer(request)) ?? node.handle(request))
  return render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <I18nProvider initial="en">
          <KeyStoreProvider store={memoryKeyStore()}>
            <DeviceKeyProvider>
              <div data-testid="part">{part}</div>
            </DeviceKeyProvider>
          </KeyStoreProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
}

const text = () => screen.getByTestId('part')
const settle = () => new Promise((done) => setTimeout(done, 60))
/** The mock's answer to a read, to be changed and given back. */
async function answerOf(node: Node, path: string) {
  return (await node.handle(new Request(`http://mock.local${path}`))).json()
}

describe('the browsers row', () => {
  const isDevices = (request: Request) => pathOf(request) === '/api/devices'
  const Value = browsersRow.Value
  const Detail = browsersRow.Detail

  it('counts each device the node lists once, across the orgs', async () => {
    const node = createTestNode()
    const list = await answerOf(node, '/api/devices')
    const [org] = list.orgs
    const first = org.devices[0]
    const twice = { ...list, orgs: [{ ...org, devices: [first, { ...first, id: 'd-other' }] }, { ...org, devices: [first] }] }
    show(node, (request) => (isDevices(request) ? Response.json(twice) : undefined), <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent('2'))
  })

  it('says it could not be read when the list failed, and draws a bar and no number while it is read', async () => {
    const failed = show(createTestNode(), (request) => (isDevices(request) ? failure(503) : undefined), <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent(UNREADABLE))
    failed.unmount()
    show(createTestNode(), (request) => (isDevices(request) ? hang() : undefined), <Value context={context} />)
    await settle()
    expect(text().textContent).toBe('')
  })

  it('opens with the failure and a way to read again, then shows the browsers once the list is read', async () => {
    let isDown = true
    show(createTestNode(), (request) => (isDevices(request) && isDown ? failure(503) : undefined), <Detail context={context} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not be read.')
    isDown = false
    await userEvent.click(screen.getByRole('button', { name: 'Read again' }))
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
  })
})

describe('the home node row', () => {
  const isMe = (request: Request) => pathOf(request) === '/api/me'
  const isAbout = (request: Request) => pathOf(request) === '/api/about'
  const Value = nodeRow.Value
  const Detail = nodeRow.Detail

  it('says connected once the node has said who the viewer is', async () => {
    show(createTestNode(), () => undefined, <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent('Connected'))
  })

  it('says it could not be read when the node did not say, and nothing while it is asked', async () => {
    const failed = show(createTestNode(), (request) => (isMe(request) ? failure(503) : undefined), <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent(UNREADABLE))
    expect(text()).not.toHaveTextContent('Connected')
    failed.unmount()
    show(createTestNode(), (request) => (isMe(request) ? hang() : undefined), <Value context={context} />)
    await settle()
    expect(text().textContent).toBe('')
  })

  it('opens with the version as the node gave it, or as could not be read, and the state apart from it', async () => {
    const node = createTestNode()
    const about = await answerOf(node, '/api/about')
    const shown = show(node, () => undefined, <Detail context={context} />)
    const version = (await screen.findByText('Version')).nextElementSibling as HTMLElement
    await waitFor(() => expect(version).toHaveTextContent(about.node))
    shown.unmount()
    show(node, (request) => (isAbout(request) ? failure(503) : undefined), <Detail context={context} />)
    const failedVersion = (await screen.findByText('Version')).nextElementSibling as HTMLElement
    await waitFor(() => expect(failedVersion).toHaveTextContent(UNREADABLE))
    expect((screen.getByText('State').nextElementSibling as HTMLElement).textContent).toBe('Connected')
  })

  it('draws a bar, and not a failure, for a fact the node has not yet answered', async () => {
    show(createTestNode(), (request) => (isAbout(request) ? hang() : undefined), <Detail context={context} />)
    const version = (await screen.findByText('Version')).nextElementSibling as HTMLElement
    await settle()
    expect(version.textContent).toBe('')
    expect(version.firstElementChild).not.toBeNull()
  })

  it('says the state could not be read when only that read failed, and a bar while it is read', async () => {
    const hung = show(createTestNode(), (request) => (isMe(request) ? hang() : undefined), <Detail context={context} />)
    await settle()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    hung.unmount()
    show(createTestNode(), (request) => (isMe(request) ? failure(503) : undefined), <Detail context={context} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not be read.')
  })

  it('reads again what failed, and shows the node’s facts once it answers', async () => {
    let isDown = true
    show(createTestNode(), (request) => (isMe(request) && isDown ? failure(503) : undefined), <Detail context={context} />)
    const readAgain = await screen.findByRole('button', { name: 'Read again' })
    isDown = false
    await userEvent.click(readAgain)
    expect(await screen.findByText('Version')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})

describe('the members row', () => {
  const isAnyMembers = (request: Request) => /^\/api\/orgs\/[^/]+\/members$/.test(pathOf(request))
  const Value = membersRow.Value

  it('says how many people the orgs the owner reads have, all of them together', async () => {
    const node = createTestNode({ members: true })
    const members = await answerOf(node, '/api/orgs/acme/members')
    show(node, () => undefined, <Value context={context} />)
    expect(members.members.length).toBeGreaterThan(0)
    await waitFor(() => expect(text()).toHaveTextContent(new RegExp(`^${members.members.length} people$`)))
  })

  it('says it could not be read when the node would not say which orgs the owner can read', async () => {
    show(createTestNode({ members: true }), (request) => (pathOf(request) === '/api/about' ? failure(503) : undefined), <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent(UNREADABLE))
  })

  it('draws no number and no failure while the people are being read', async () => {
    show(createTestNode({ members: true }), (request) => (isAnyMembers(request) ? hang() : undefined), <Value context={context} />)
    await settle()
    expect(text().textContent).toBe('')
  })
})

describe('the node response speed row', () => {
  const isMetrics = (request: Request) => pathOf(request) === '/api/metrics'
  const Value = speedRow.Value
  const Offer = ({ isMember = true }: { isMember?: boolean }) => <p>{speedRow.useOffer({ ...context, isMember })}</p>

  it('says the median of the node’s own reads as the bucket the node gave', async () => {
    show(createTestNode({ metrics: 'usual' }), () => undefined, <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent(/\d/))
    expect(text()).not.toHaveTextContent('Not measured')
  })

  it('says not measured for a node that has measured nothing yet', async () => {
    show(createTestNode({ metrics: 'empty' }), () => undefined, <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent('Not measured'))
  })

  it('says it could not be read when the node failed, and draws a bar while it is read', async () => {
    const failed = show(createTestNode({ metrics: 'usual' }), (request) => (isMetrics(request) ? failure(503) : undefined), <Value context={context} />)
    await waitFor(() => expect(text()).toHaveTextContent(UNREADABLE))
    failed.unmount()
    show(createTestNode({ metrics: 'usual' }), (request) => (isMetrics(request) ? hang() : undefined), <Value context={context} />)
    await settle()
    expect(text().textContent).toBe('')
  })

  it('is offered once the node has measured, and when it failed to answer (that is not a refusal)', async () => {
    const answered = show(createTestNode({ metrics: 'usual' }), () => undefined, <Offer />)
    await waitFor(() => expect(text()).toHaveTextContent('yes'))
    answered.unmount()
    show(createTestNode({ metrics: 'usual' }), (request) => (isMetrics(request) ? failure(503) : undefined), <Offer />)
    await waitFor(() => expect(text()).toHaveTextContent('yes'))
  })

  it('is left out when the node refuses the measurements to the viewer (403) or the viewer is hosted, and is not decided while they are asked', async () => {
    const refused = show(createTestNode({ metrics: 'usual' }), (request) => (isMetrics(request) ? failure(403) : undefined), <Offer />)
    await waitFor(() => expect(text()).toHaveTextContent('no'))
    refused.unmount()
    const hosted = show(createTestNode({ metrics: 'usual' }), () => undefined, <Offer isMember={false} />)
    await waitFor(() => expect(text()).toHaveTextContent('no'))
    hosted.unmount()
    show(createTestNode({ metrics: 'usual' }), (request) => (isMetrics(request) ? hang() : undefined), <Offer />)
    await settle()
    expect(text()).toHaveTextContent('loading')
  })
})
