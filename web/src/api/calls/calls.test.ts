import { CALL_MODULES, featureCalls } from './index'
import type { Transport } from './transport'

/** A transport that sends nothing: what a module does with it when it is made is all that is looked at here. */
const transport: Transport = { get: () => Promise.reject(new Error('not sent')), post: () => Promise.reject(new Error('not sent')), remove: () => Promise.reject(new Error('not sent')) }

describe('the calls of the features', () => {
  it('put together as every module made them: no two features give a call the same name, so none replaces another', () => {
    const names = CALL_MODULES.flatMap((feature) => Object.keys(feature(transport)))
    expect(new Set(names).size).toBe(names.length)
    expect(Object.keys(featureCalls(transport)).sort()).toEqual([...names].sort())
  })

  it('make a call by the transport they are given: a read is a read, a write is a write, a removal is a removal', async () => {
    const sent: string[] = []
    const recording: Transport = {
      get: <T,>(target: { route: string }) => (sent.push(target.route), Promise.resolve({ publicKey: 'k', keyId: 'i' } as T)),
      post: <T,>(target: { route: string }) => (sent.push(target.route), Promise.resolve({} as T)),
      remove: (target) => (sent.push(target.route), Promise.resolve(undefined)),
    }
    const calls = featureCalls(recording)
    await calls.vapidKey()
    await calls.registerPushSubscription({ endpoint: 'https://push.example.com/a', p256dh: 'k', auth: 'a', label: 'Browser' } as never)
    await calls.removePushSubscription('abc')
    expect(sent).toEqual(['GET /api/push/vapid', 'POST /api/push/subscriptions', 'DELETE /api/push/subscriptions/{id}'])
  })
})
