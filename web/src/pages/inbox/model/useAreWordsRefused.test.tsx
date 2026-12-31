import { QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '@/api/client'
import { ApiProvider, useApi } from '@/api/context'
import { conversationsQuery, devicesQuery } from '@/api/queries'
import { createQueryClient } from '@/api/queryClient'
import { KeyStoreProvider } from '@/device/context'
import { DeviceKeyProvider, settledDeviceKey, useDeviceKey } from '@/device/useDeviceKey'
import { useRead } from '@/shared/reading'
import { memoryKeyStore } from '@/test/render'
import { useAreWordsRefused } from './useAreWordsRefused'

const DEVICES = '/api/devices'
const LIST = '/api/conversations'
type Answer = () => Response | Promise<Response>

const json = (body: unknown): Answer => () => new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } })
const failing: Answer = () => new Response(JSON.stringify({ error: 'not now' }), { status: 503 })
const refusing: Answer = () => new Response(JSON.stringify({ error: 'not yours' }), { status: 403 })
const waiting: Answer = () => new Promise<Response>(() => {})

/** An agent of the team as the list gives it; a team that takes no words has no `takesCustody`. */
const agent = (takesCustody?: readonly string[], place: { org?: string; team?: string } = {}) => ({
  org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', isAwaitingReply: false, ...place, ...(takesCustody === undefined ? {} : { takesCustody }),
})
const listing = (...agents: unknown[]): Answer => json({ agents, unavailable: [] })

interface Given { custody?: string; org?: string; isListed?: boolean; list?: Answer; devices?: Answer; isReadElsewhere?: boolean }

/** The hook on a page whose other parts read the devices and the list, as the menu and the talk window do. */
async function known({ custody = 'browser', org = 'acme', isListed = true, list = listing(agent(['hardware'])), devices, isReadElsewhere = true }: Given = {}) {
  const store = memoryKeyStore()
  const held = await settledDeviceKey(store)
  if (held.status !== 'ready') throw new Error('no key')
  const device = { id: 'd-1', label: 'Browser', publicKey: held.key.publicKey, addedAt: '2026-11-24T12:00:00Z', custody }
  const answers = new Map<string, Answer>([[DEVICES, devices ?? json({ orgs: [{ org: 'acme', label: 'Acme', devices: isListed ? [device] : [] }], requests: [] })], [LIST, list]])
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const { pathname } = new URL(request.url)
    asked.push(pathname)
    return (answers.get(pathname) as Answer)()
  })
  const queryClient = createQueryClient([0])
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={client}>
        <KeyStoreProvider store={store}>
          <DeviceKeyProvider>{children}</DeviceKeyProvider>
        </KeyStoreProvider>
      </ApiProvider>
    </QueryClientProvider>
  )
  const { result } = renderHook(
    () => {
      const api = useApi()
      const read = [useRead({ ...devicesQuery(api), enabled: isReadElsewhere }), useRead({ ...conversationsQuery(api), enabled: isReadElsewhere })].map((one) => one.status)
      return { key: useDeviceKey().status, read, isRefused: useAreWordsRefused(org, 'app') }
    },
    { wrapper },
  )
  await waitFor(() => expect(result.current.key).toBe('ready'))
  return { result, asked, answers, readAgain: (path: string) => act(() => queryClient.refetchQueries({ queryKey: path === LIST ? conversationsQuery(client).queryKey : devicesQuery(client).queryKey })) }
}
const READ = ['complete', 'complete']

describe('whether it is known that the team takes no words from this browser', () => {
  it.each([
    ['the team takes them only from a key in hardware, and this one is in the browser', { custody: 'browser' }],
    ['the team takes them from a browser, and this key is in a file', { custody: 'file', list: listing(agent(['hardware', 'browser'])) }],
    ['the team takes none at all', { list: listing(agent()) }],
  ])('is known where %s', async (_case, given) => {
    const { result } = await known(given)
    await waitFor(() => expect(result.current).toMatchObject({ read: READ, isRefused: true }))
  })

  it.each([
    ['the team takes them from this browser', { list: listing(agent(['hardware', 'browser'])) }],
    ['only another team is listed', { list: listing(agent(['hardware'], { team: 'site' })) }],
    ['only a team of that name in another org is listed', { list: listing(agent(['hardware'], { org: 'lab' })) }],
    ['no agent is listed', { list: listing() }],
    ['the org does not hold the key of this browser', { isListed: false }],
    ['the request is of an org without devices of the viewer', { org: 'lab', list: listing(agent(['hardware'], { org: 'lab' })) }],
  ])('is not known where %s', async (_case, given) => {
    const { result } = await known(given)
    await waitFor(() => expect(result.current.read).toEqual(READ))
    expect(result.current.isRefused).toBe(false)
  })

  it.each([
    ['the list is being read', { list: waiting }, ['complete', 'loading']],
    ['the list could not be read', { list: failing }, ['complete', 'unreadable']],
    ['the list is not for the viewer', { list: refusing }, ['complete', 'unreadable']],
    ['the devices are being read', { devices: waiting }, ['loading', 'complete']],
    ['the devices could not be read', { devices: failing }, ['unreadable', 'complete']],
  ])('is not known where %s', async (_case, given, read) => {
    const { result } = await known(given)
    await waitFor(() => expect(result.current.read).toEqual(read))
    expect(result.current.isRefused).toBe(false)
  })

  it.each([LIST, DEVICES])('is not known any more once the next read of %s failed, though its older answer is held', async (path) => {
    const { result, answers, readAgain } = await known()
    await waitFor(() => expect(result.current.isRefused).toBe(true))
    answers.set(path, failing)
    await readAgain(path)
    await waitFor(() => expect(result.current.isRefused).toBe(false))
    expect(result.current.read).toEqual(READ)
  })

  it('asks the node nothing itself', async () => {
    const { result, asked } = await known({ isReadElsewhere: false })
    await new Promise((settle) => setTimeout(settle, 50))
    expect(asked).toEqual([])
    expect(result.current.isRefused).toBe(false)
  })
})
