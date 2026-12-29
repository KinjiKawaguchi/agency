import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactNode } from 'react'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import { KeyStoreProvider } from '@/device/context'
import { DeviceKeyProvider } from '@/device/useDeviceKey'
import { I18nProvider } from '@/i18n'
import { memoryKeyStore } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import type { SettingsContext } from '../../model/row'
import { signersRow } from '../signers/signersRow'
import { nodeRow } from '../node/nodeRow'

type Node = ReturnType<typeof createTestNode>
type Answer = (request: Request) => Response | Promise<Response> | undefined

const failure = (status: number) => new Response(JSON.stringify({ error: `failure ${status}` }), { status })
const hang = () => new Promise<Response>(() => {})
const pathOf = (request: Request) => new URL(request.url, 'http://mock.local').pathname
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
              {part}
            </DeviceKeyProvider>
          </KeyStoreProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
}

const settle = () => new Promise((done) => setTimeout(done, 60))
/** The mock's answer to a read, to be changed and given back. */
async function answerOf(node: Node, path: string) {
  return (await node.handle(new Request(`http://mock.local${path}`))).json()
}

describe('the browsers row', () => {
  const isDevices = (request: Request) => pathOf(request) === '/api/devices'
  const Detail = signersRow.Detail

  it('opens with the failure and a way to read again, then shows the browsers once the list is read', async () => {
    let isDown = true
    show(createTestNode(), (request) => (isDevices(request) && isDown ? failure(503) : undefined), <Detail context={context} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
    isDown = false
    await userEvent.click(screen.getByRole('button', { name: 'Load again' }))
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
  })
})

describe('the home node row', () => {
  const isMe = (request: Request) => pathOf(request) === '/api/me'
  const isAbout = (request: Request) => pathOf(request) === '/api/about'
  const Detail = nodeRow.Detail

  it('opens with the version as the node gave it, or as could not be read, and the home node in use either way', async () => {
    const node = createTestNode()
    const about = await answerOf(node, '/api/about')
    const shown = show(node, () => undefined, <Detail context={context} />)
    expect(await screen.findByText(`v${about.node}`)).toBeInTheDocument()
    shown.unmount()
    show(node, (request) => (isAbout(request) ? failure(503) : undefined), <Detail context={context} />)
    expect(await screen.findByText('Its version could not be read')).toBeInTheDocument()
    expect(screen.getByText('In use')).toBeInTheDocument()
  })

  it('draws a bar, and not a failure, for a fact the node has not yet answered', async () => {
    show(createTestNode(), (request) => (isAbout(request) ? hang() : undefined), <Detail context={context} />)
    const facts = (await screen.findByText('In use')).closest('li')?.querySelector('.settings-node-facts') as HTMLElement
    await settle()
    expect(facts.textContent).toBe('')
    expect(facts.querySelector('.skeleton')).not.toBeNull()
  })

  it('says the state could not be read when only that read failed, and a bar while it is read', async () => {
    const hung = show(createTestNode(), (request) => (isMe(request) ? hang() : undefined), <Detail context={context} />)
    await settle()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    hung.unmount()
    show(createTestNode(), (request) => (isMe(request) ? failure(503) : undefined), <Detail context={context} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
  })

  it('reads again what failed, and shows the node’s facts once it answers', async () => {
    let isDown = true
    show(createTestNode(), (request) => (isMe(request) && isDown ? failure(503) : undefined), <Detail context={context} />)
    const readAgain = await screen.findByRole('button', { name: 'Load again' })
    isDown = false
    await userEvent.click(readAgain)
    expect(await screen.findByText('In use')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
