import { at } from '../routes'
import { CALL_MODULES, featureCalls } from './index'
import { talkCalls } from './talk'
import type { Transport } from './transport'

/** A transport that sends nothing: what a module does with it when it is made is all that is looked at here. */
const transport: Transport = { get: () => Promise.reject(new Error('not sent')), post: () => Promise.reject(new Error('not sent')), put: () => Promise.reject(new Error('not sent')), remove: () => Promise.reject(new Error('not sent')) }

describe('the calls of the features', () => {
  it('put together as every module made them: no two features give a call the same name, so none replaces another', () => {
    const names = CALL_MODULES.flatMap((feature) => Object.keys(feature(transport)))
    expect(new Set(names).size).toBe(names.length)
    expect(Object.keys(featureCalls(transport)).sort()).toEqual([...names].sort())
  })

  it('are the shell’s alone: the calls of a page that loads on demand are made with `api.calls(module)` by that page, so that they are not in the script every page loads', () => {
    // A call added to this list is in the first script: add it only for a feature that script itself makes calls of (the notices, the outbox, the device the page runs on, telemetry).
    expect(Object.keys(featureCalls(transport)).sort()).toEqual(
      ['conversation', 'conversations', 'devices', 'registerPushSubscription', 'registerPushToken', 'removePushSubscription', 'reportTelemetry', 'sendMessage', 'vapidKey'].sort(),
    )
  })

  it('make a call by the transport they are given: a read is a read, a write is a write, a removal is a removal', async () => {
    const sent: string[] = []
    const recording: Transport = {
      get: <T,>(target: { route: string }) => (sent.push(target.route), Promise.resolve({ publicKey: 'k', keyId: 'i' } as T)),
      post: <T,>(target: { route: string }) => (sent.push(target.route), Promise.resolve({} as T)),
      put: <T,>(target: { route: string }) => (sent.push(target.route), Promise.resolve({} as T)),
      remove: (target) => (sent.push(target.route), Promise.resolve(undefined)),
    }
    const calls = featureCalls(recording)
    await calls.vapidKey()
    await calls.registerPushSubscription({ endpoint: 'https://push.example.com/a', p256dh: 'k', auth: 'a', label: 'Browser' } as never)
    await calls.removePushSubscription('abc')
    expect(sent).toEqual(['GET /api/push/vapid', 'POST /api/push/subscriptions', 'DELETE /api/push/subscriptions/{id}'])
  })

  it('ask the talk list to search with the words in the body and never in the address, and to move a read mark with the entry in the body', async () => {
    const sent: Array<{ route: string; path: string; body: unknown }> = []
    const recording: Transport = {
      get: () => Promise.reject(new Error('not sent')),
      post: <T,>(target: { route: string; path: string }, body?: unknown) => (sent.push({ route: target.route, path: target.path, body }), Promise.resolve(({ agents: [], unavailable: [], unread: 2 }) as T)),
      put: () => Promise.reject(new Error('not sent')),
      remove: () => Promise.reject(new Error('not sent')),
    }
    const talk = talkCalls(recording)
    await talk.searchConversations('the sign-in & more?')
    expect(await talk.markConversationRead('acme', 'app', 'lead', 'c-0002')).toBe(2)
    const search = at('POST /api/conversations/search')
    const mark = at('POST /api/orgs/{org}/teams/{team}/conversations/{target}/read', { org: 'acme', team: 'app', target: 'lead' })
    expect(sent).toEqual([
      { ...search, body: { q: 'the sign-in & more?' } },
      { ...mark, body: { through: 'c-0002' } },
    ])
    // The words are in the body: the path is the template's, with nothing of them in it.
    expect(search.path).toBe(search.route.slice('POST '.length))
    await expect(talk.markConversationRead('acme', 'app', '..', 'c-1')).rejects.toMatchObject({ status: 404, message: 'No such conversation.' })
    expect(sent).toHaveLength(2)
  })
})
