// @vitest-environment jsdom
import sample from '../../../../testdata/plugins.sample.json' with { type: 'json' }
import { createApiClient } from '../../api/client'
import { unitPluginsCalls } from '../../api/calls/unitPlugins'
import { createMockNode, MOCK_TOKEN } from '../node'
import { optionsFromQuery, queryOfFeatures } from './index'

const nodeWith = (options: Parameters<typeof createMockNode>[0]) => {
  const node = createMockNode(options)
  return { node, api: createApiClient((request) => node.handle(request)) }
}
const write = (method: string, path: string, body?: unknown, token: string = MOCK_TOKEN) =>
  new Request(`http://mock.local${path}`, { method, headers: { 'x-agency-token': token, ...(body === undefined ? {} : { 'content-type': 'application/json' }) }, ...(body === undefined ? {} : { body: JSON.stringify(body) }) })

describe('the mock node’s plugins of a unit', () => {
  it('answers the panels and the attachments it is given, for a unit of an org of the account', async () => {
    const { api } = nodeWith({ plugins: 'sample', unitPanels: 'sample', orgAttachments: 'sample' })
    expect(await api.calls(unitPluginsCalls).unitPlugins('acme', 'app', 'en')).toEqual(sample.unit)
    expect(await api.calls(unitPluginsCalls).orgPlugins('acme')).toEqual(sample.org)
  })

  it('has no panel and no attachment unless it is given them, and none for an org the account is not in', async () => {
    const { api } = nodeWith({ plugins: 'sample', unitPanels: 'sample', orgAttachments: 'sample' })
    expect((await nodeWith({ plugins: 'sample' }).api.calls(unitPluginsCalls).unitPlugins('acme', 'app', 'en')).panels).toEqual([])
    await expect(api.calls(unitPluginsCalls).unitPlugins('other', 'app', 'en')).rejects.toMatchObject({ status: 404 })
    await expect(api.calls(unitPluginsCalls).orgPlugins('other')).rejects.toMatchObject({ status: 404 })
  })

  it('fails a read with the status it is told to', async () => {
    const { api } = nodeWith({ plugins: 'sample', unitPluginsFailWith: 500 })
    await expect(api.calls(unitPluginsCalls).unitPlugins('acme', 'app', 'en')).rejects.toMatchObject({ status: 500 })
    await expect(api.calls(unitPluginsCalls).orgPlugins('acme')).rejects.toMatchObject({ status: 500 })
  })

  it('takes an attachment of a plugin of the list and answers it with the node’s defaults, and refuses the rest as the node does', async () => {
    const { api, node } = nodeWith({ plugins: 'sample' })
    expect(await api.calls(unitPluginsCalls).attachPlugin('acme', 'app', 'uptime', {})).toEqual({ org: 'acme', unit: 'app', plugin: 'uptime', settings: {}, limits: [], onBroken: [], everySeconds: 3600 })
    expect(await api.calls(unitPluginsCalls).attachPlugin('acme', 'app', 'uptime', { onBroken: ['mark'], everySeconds: 600 })).toMatchObject({ onBroken: ['mark'], everySeconds: 600 })
    await expect(api.calls(unitPluginsCalls).attachPlugin('acme', 'app', 'nothing', {})).rejects.toMatchObject({ status: 404 })
    await expect(api.calls(unitPluginsCalls).attachPlugin('other', 'app', 'uptime', {})).rejects.toMatchObject({ status: 404 })
    expect((await node.handle(write('PUT', '/api/orgs/acme/units/app/plugins/uptime', { colour: 'red' }))).status).toBe(400)
    expect((await node.handle(write('PUT', '/api/orgs/acme/units/app/plugins/uptime', {}, 'wrong'))).status).toBe(403)
  })

  it('detaches with nothing answered, and only with the write token', async () => {
    const { api, node } = nodeWith({ plugins: 'sample' })
    await expect(api.calls(unitPluginsCalls).detachPlugin('acme', 'app', 'uptime')).resolves.toBeUndefined()
    expect((await node.handle(write('DELETE', '/api/orgs/acme/units/app/plugins/uptime', undefined, 'wrong'))).status).toBe(403)
  })

  it('does not serve the routes to a node without the capability', async () => {
    const { api } = nodeWith({})
    await expect(api.calls(unitPluginsCalls).unitPlugins('acme', 'app', 'en')).rejects.toMatchObject({ status: 404 })
  })
})

describe('the address that switches the mock node’s plugins on', () => {
  const off = { evaluation: false, activity: false, usage: false, participants: false, outcomes: false, webPush: false, webPushFailing: false }

  it('gives the list with `plugins=1`, and the panels and attachments of the sample too with `pluginPanels=1`', () => {
    expect(optionsFromQuery(new URLSearchParams('plugins=1'), off)).toMatchObject({ plugins: 'sample' })
    expect(optionsFromQuery(new URLSearchParams('plugins=1'), off)).not.toHaveProperty('unitPanels')
    expect(optionsFromQuery(new URLSearchParams('plugins=1&pluginPanels=1'), off)).toMatchObject({ plugins: 'sample', unitPanels: 'sample', orgAttachments: 'sample' })
    expect(optionsFromQuery(new URLSearchParams('pluginPanels=1'), off)).not.toHaveProperty('unitPanels')
  })

  it('writes both back as the address that asked for them', () => {
    expect(queryOfFeatures({ plugins: 'sample', unitPanels: 'sample', orgAttachments: 'sample' })).toEqual(expect.arrayContaining([['plugins', '1'], ['pluginPanels', '1']]))
    expect(queryOfFeatures({ plugins: 'sample' })).not.toEqual(expect.arrayContaining([['pluginPanels', '1']]))
  })
})
