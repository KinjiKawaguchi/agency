import { at } from '../routes'
import type { Transport } from './transport'
import { unitPluginsCalls } from './unitPlugins'

const sample = {
  panels: { org: 'acme', unit: 'app', panels: [] },
  attachments: { org: 'acme', attachments: [] },
  attachment: { org: 'acme', unit: 'app', plugin: 'uptime', settings: {}, limits: [], onBroken: ['mark'], everySeconds: 3600 },
}

describe('the calls of a unit’s plugins', () => {
  it('make each by its own method and route, with the names in the address and the attachment in the body', async () => {
    const sent: Array<{ route: string; path: string; body?: unknown }> = []
    const recording: Transport = {
      get: <T,>(target: { route: string; path: string }) => (sent.push({ route: target.route, path: target.path }), Promise.resolve((target.route === 'GET /api/plugins' ? { plugins: [] } : target.route.endsWith('/units/{unit}/plugins') ? sample.panels : sample.attachments) as T)),
      post: () => Promise.reject(new Error('not sent')),
      put: <T,>(target: { route: string; path: string }, body: unknown) => (sent.push({ route: target.route, path: target.path, body }), Promise.resolve(sample.attachment as T)),
      remove: (target) => (sent.push({ route: target.route, path: target.path }), Promise.resolve(undefined)),
    }
    const calls = unitPluginsCalls(recording)
    await calls.unitPlugins('acme', 'app', 'ja')
    await calls.orgPlugins('acme')
    expect(await calls.pluginSpecs()).toEqual([])
    const input = { limits: [{ rule: 'slow', limit: '2' }], onBroken: ['mark' as const], everySeconds: 3600 }
    expect(await calls.attachPlugin('acme', 'app', 'uptime', input)).toEqual(sample.attachment)
    expect(await calls.detachPlugin('acme', 'app', 'uptime')).toBeUndefined()
    expect(sent).toEqual([
      at('GET /api/orgs/{org}/units/{unit}/plugins', { org: 'acme', unit: 'app' }, { lang: 'ja' }),
      at('GET /api/orgs/{org}/plugins', { org: 'acme' }),
      at('GET /api/plugins'),
      { ...at('PUT /api/orgs/{org}/units/{unit}/plugins/{plugin}', { org: 'acme', unit: 'app', plugin: 'uptime' }), body: input },
      at('DELETE /api/orgs/{org}/units/{unit}/plugins/{plugin}', { org: 'acme', unit: 'app', plugin: 'uptime' }),
    ])
  })

  it('refuse a unit or a plugin that would not stay one path segment, before any request', async () => {
    const never: Transport = { get: () => Promise.reject(new Error('sent')), post: () => Promise.reject(new Error('sent')), put: () => Promise.reject(new Error('sent')), remove: () => Promise.reject(new Error('sent')) }
    const calls = unitPluginsCalls(never)
    await expect(calls.unitPlugins('acme', '..', 'en')).rejects.toThrow('cannot be asked for')
    await expect(calls.attachPlugin('acme', 'app', '', {})).rejects.toThrow('cannot be asked for')
  })

  it('turn an answer that is not what the route promises into a 503, not a crash', async () => {
    const bad: Transport = { get: () => Promise.resolve({ org: 'acme', unit: 'app' } as never), post: () => Promise.reject(new Error('x')), put: () => Promise.resolve({} as never), remove: () => Promise.resolve(undefined) }
    const calls = unitPluginsCalls(bad)
    await expect(calls.unitPlugins('acme', 'app', 'en')).rejects.toMatchObject({ status: 503 })
    await expect(calls.attachPlugin('acme', 'app', 'uptime', {})).rejects.toMatchObject({ status: 503 })
  })
})
