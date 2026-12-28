import { QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import { createMockNode } from '@/mock/node'
import { memoryKeyStore } from '@/test/render'
import { KeyStoreProvider } from '@/device/context'
import { useDeviceCustody, useSigningState } from '@/device/useDecide'
import { DeviceKeyProvider, settledDeviceKey, useDeviceKey } from '@/device/useDeviceKey'
import { useThisDeviceId } from '@/device/useThisDeviceId'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'

type Node = ReturnType<typeof createMockNode>

const failure = (status: number) => new Response(JSON.stringify({ error: `failure ${status}` }), { status })
const isDevicesRead = (request: Request) => new URL(request.url).pathname === '/api/devices'
const hang = () => new Promise<Response>(() => {})

/** A browser whose key is made, and which the node lists as added (or, when `isAdded` is false, does not list). */
async function browser(isAdded: boolean) {
  const node = createMockNode()
  const keyStore = memoryKeyStore()
  if (isAdded) {
    const held = await settledDeviceKey(keyStore)
    if (held.status !== 'ready') throw new Error('no key')
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: held.key.publicKey })
    node.addDeviceFromTerminal(held.key.pairingCode)
  }
  return { node, keyStore }
}

function renderOn<T>(hook: () => T, { node, keyStore }: { node: Node; keyStore: ReturnType<typeof memoryKeyStore> }, handle: (request: Request) => Promise<Response> = (request) => node.handle(request)) {
  const client = createApiClient(handle)
  const queryClient = createQueryClient([0, 0])
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={client}>
        <KeyStoreProvider store={keyStore}>
          <DeviceKeyProvider>{children}</DeviceKeyProvider>
        </KeyStoreProvider>
      </ApiProvider>
    </QueryClientProvider>
  )
  return renderHook(hook, { wrapper })
}

/** The hook's answer, once the key is there: before that every hook has nothing to say whatever the node answers. */
const afterTheKey = <T,>(hook: () => T) => () => ({ key: useDeviceKey().status, answer: hook() })

const answering = (node: Node, devices: (request: Request) => Promise<Response>) => (request: Request) => (isDevicesRead(request) ? devices(request) : node.handle(request))

describe('whether this device can sign', () => {
  it('is being checked while the node has not listed the devices', async () => {
    const held = await browser(true)
    const { result } = renderOn(afterTheKey(() => useSigningState('acme')), held, answering(held.node, hang))
    await waitFor(() => expect(result.current.key).toBe('ready'))
    expect(result.current.answer).toBe('checking')
  })

  it('is not known, and not "not added", when the list of devices could not be read', async () => {
    const held = await browser(true)
    const { result } = renderOn(afterTheKey(() => useSigningState('acme')), held, answering(held.node, () => Promise.resolve(failure(503))))
    await waitFor(() => expect(result.current).toMatchObject({ key: 'ready', answer: 'unknown' }))
  })

  it('is not added for a key the org does not list', async () => {
    const { result } = renderOn(() => useSigningState('acme'), await browser(false))
    await waitFor(() => expect(result.current).toBe('not-added'))
  })

  it('is ready for a key the org lists', async () => {
    const { result } = renderOn(() => useSigningState('acme'), await browser(true))
    await waitFor(() => expect(result.current).toBe('ready'))
  })

  it('is ready only in the org that lists the key', async () => {
    const { result } = renderOn(() => useSigningState('another'), await browser(true))
    await waitFor(() => expect(result.current).toBe('not-added'))
  })
})

describe('where this device’s key is kept in an org', () => {
  it('is nothing while the list is being read, and when it could not be', async () => {
    const held = await browser(true)
    const reading = renderOn(() => useDeviceCustody('acme'), held, answering(held.node, hang))
    const failed = renderOn(() => useDeviceCustody('acme'), held, answering(held.node, () => Promise.resolve(failure(503))))
    await waitFor(() => expect(failed.result.current).toBeUndefined())
    expect(reading.result.current).toBeUndefined()
  })

  it('is nothing for a key the org does not list', async () => {
    const { result } = renderOn(() => useDeviceCustody('acme'), await browser(false))
    await new Promise((settle) => setTimeout(settle, 50))
    expect(result.current).toBeUndefined()
  })

  it('is what the org lists for a key it holds', async () => {
    const { result } = renderOn(() => useDeviceCustody('acme'), await browser(true))
    await waitFor(() => expect(result.current).toBeDefined())
  })
})

describe('the id this browser’s device has', () => {
  it('is nothing for a browser the node does not list, while the list is read, and when it could not be', async () => {
    const notAdded = renderOn(() => useThisDeviceId(), await browser(false))
    const held = await browser(true)
    const reading = renderOn(() => useThisDeviceId(), held, answering(held.node, hang))
    const failed = renderOn(() => useThisDeviceId(), held, answering(held.node, () => Promise.resolve(failure(503))))
    await new Promise((settle) => setTimeout(settle, 50))
    expect(notAdded.result.current).toBeUndefined()
    expect(reading.result.current).toBeUndefined()
    expect(failed.result.current).toBeUndefined()
  })

  it('asks the node nothing until the key is there, since without a key it has nothing to look for', async () => {
    const held = await browser(true)
    const asked: string[] = []
    const { result } = renderOn(() => useThisDeviceId(), held, (request) => {
      asked.push(new URL(request.url).pathname)
      return held.node.handle(request)
    })
    expect(asked).not.toContain('/api/devices')
    await waitFor(() => expect(result.current).toBeDefined())
    expect(asked).toContain('/api/devices')
  })

  it('is the id the node gave the key, once the list is read', async () => {
    const { result } = renderOn(() => useThisDeviceId(), await browser(true))
    await waitFor(() => expect(result.current).toMatch(/^d-[0-9a-f]+$/))
  })
})
