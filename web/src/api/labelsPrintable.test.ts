// @vitest-environment jsdom
import { createApiClient } from './client'
import decisionLog from '../../../testdata/client/decision-log.json' with { type: 'json' }
import deviceList from '../../../testdata/client/device-list.json' with { type: 'json' }
import deviceRequest from '../../../testdata/client/device-request.json' with { type: 'json' }
import me from '../../../testdata/client/me.json' with { type: 'json' }
import snapshot from '../../../testdata/client/team-snapshot-local.json' with { type: 'json' }

const dirty = 'Al\u202Ece'
const json = (body: unknown) => Promise.resolve(new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } }))

// Each answer is a fixture that the client takes whole, with a label put in that hides a character.
const dirtyMe = { ...me, account: { ...me.account, label: dirty }, orgs: [{ ...me.orgs[0], label: dirty }] }
const dirtyDevices = { ...deviceList, orgs: [{ org: 'acme', devices: [{ ...deviceList.orgs[0]?.devices[0], label: dirty }] }], requests: [{ ...deviceRequest, label: dirty }] }
const dirtyView = {
  ...snapshot,
  view: { ...snapshot.view, label: dirty, people: [{ ...snapshot.view.people[0], label: dirty }], requests: [{ ...snapshot.view.requests[0], title: dirty }] },
  relayedFor: { 'r-1': dirty },
}
const dirtyLog = { entries: [{ ...decisionLog.entries[0], choiceLabel: dirty, title: dirty, relayedFor: { id: 'finance', label: dirty } }] }

describe('the labels the page reads from the node', () => {
  it('are printable in every answer: the viewer, the devices, a team’s view, the decision log', async () => {
    const api = createApiClient((request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (path === '/api/me') return json(dirtyMe)
      if (path === '/api/devices') return json(dirtyDevices)
      if (path.endsWith('/view')) return json(dirtyView)
      return json(dirtyLog)
    })
    expect((await api.me()).account.label).toBe('Al?ce')
    expect((await api.me()).orgs[0]?.label).toBe('Al?ce')
    const devices = await api.devices()
    expect([devices.orgs[0]?.devices[0]?.label, devices.requests[0]?.label]).toEqual(['Al?ce', 'Al?ce'])
    const snapshot = await api.teamSnapshot('acme', 'app')
    expect(snapshot.view.label).toBe('Al?ce')
    expect(snapshot.view.people[0]?.label).toBe('Al?ce')
    expect(snapshot.relayedFor).toEqual({ 'r-1': 'Al?ce' })
    expect(snapshot.view.requests[0]?.title, 'a title is a line an agent wrote, printed as a label is').toBe('Al?ce')
    const log = await api.decisions(10)
    expect(log.entries[0]).toMatchObject({ choiceLabel: 'Al?ce', relayedFor: { id: 'finance', label: 'Al?ce' } })
  })

  it('are not touched in what the page says about an error: a refusal’s own words stay', async () => {
    const api = createApiClient(() => Promise.resolve(new Response(JSON.stringify({ error: `no ${dirty}` }), { status: 403, headers: { 'content-type': 'application/json' } })))
    await expect(api.me()).rejects.toThrow(`no ${dirty}`)
  })
})
