import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { DraftApproval } from '../../../../../../bindings/DraftApproval'
import type { DraftAsked } from '../../../../../../bindings/DraftAsked'
import type { DraftBase } from '../../../../../../bindings/DraftBase'
import { createApiClient } from '@/api/client'
import type { OrgDefinition } from '@/api/clientApi'
import { draftCode, digestOf } from '@/rootchange/review/verify'
import { canonical } from '@/rootchange/review/words'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode, TEST_DEVICE_ID } from '@/test/testDevice'

const button = (name: string) => screen.findByRole('button', { name })
type Option = 'browser' | 'hardware' | 'extra' | 'malformed' | 'presence' | 'later' | 'refuse' | 'lost'

async function terms(body: OrgDefinition, option: Option) {
  const entry = body.units!.at(-1)!
  const line = `units[mobile]: add ${canonical(entry)}`
  return {
    org: body.org, root: body.root.publicKey, account: body.root.account, after: body.version - 1, afterDigest: body.prev,
    draft: await digestOf(body), words: option === 'extra' ? [line, 'agents: remove []'] : option === 'malformed' ? [true] : [line],
    custody: option === 'hardware' ? 'hardware' : 'browser',
  }
}

function show(option: Option) {
  const node = createTestNode({ chart: 'sample', deviceCustody: 'browser' })
  const presence = option === 'presence' ? { machine: 'Studio Mac', prompt: 'ready' } : undefined
  const calls: string[] = []
  const approvals: DraftApproval[] = []
  let waiting: DraftAsked | undefined
  const client = createApiClient(async (request) => {
    const { pathname: path, search } = new URL(request.url, 'http://mock.local')
    if (presence && path === '/api/about') {
      const about = await (await node.handle(request)).json()
      return Response.json({ ...about, capabilities: [...about.capabilities, 'draftPresence'] })
    }
    if (option === 'later' && calls.length > 1 && path.endsWith('/chart')) {
      const chart = await (await node.handle(request)).json()
      return Response.json({ ...chart, version: chart.version + 1 })
    }
    if (!path.includes('/draft')) return node.handle(request)
    calls.push(request.method + ' ' + path + search)
    if (path.endsWith('/approve')) {
      const sent: DraftApproval = await request.json()
      approvals.push(sent)
      const { org, version } = sent.draft
      if (option === 'lost') throw new Error('Disconnected')
      if (option === 'refuse') return Response.json({ message: 'Draft refused' }, { status: 409 })
      if (!presence) return Response.json({ org, version })
      const { once, draft } = sent.approval.body
      waiting = { org, once, code: draftCode(draft), machine: presence.machine, state: 'waiting' }
      return Response.json(waiting, { status: 202 })
    }
    if (path.includes('/asked/')) return Response.json({ ...waiting, state: 'signed', version: approvals[0]?.draft.version })
    if (request.method === 'POST') return Response.json({ ...await terms(await request.json(), option), presence })
    const base: DraftBase = await (await node.handle(request)).json()
    const definition = option === 'later' && calls.length > 1 ? { ...base.definition, version: base.definition.version + 1 } : base.definition
    return Response.json({ ...base, definition, presence })
  })
  renderApp({ path: '/org', node, client, enrolled: true })
  return { calls, approvals }
}

async function check(option: Option) {
  const user = userEvent.setup()
  const target = show(option)
  await user.click(await button('Change the organization'))
  await user.click(await button('Add to Development'))
  await user.click(await button('Subteam'))
  await user.type(await screen.findByLabelText('Team name'), 'Mobile')
  await user.click(await button('Add'))
  expect((await button('Add to App')).compareDocumentPosition(await button('Add to Mobile')) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  await user.click(await button('Check'))
  const sheet = within(await screen.findByRole('dialog', { name: 'Check the changes' }))
  return { ...target, sheet, user }
}

it('requires confirmation after checking every word and sends just once, without a presence query on an older node', async () => {
  const { sheet, approvals, calls, user } = await check('browser')
  const key = ['members', 'acme']
  const client = currentQueryClient()
  client.setQueryData(key, { seats: [] })
  const approve = await button('Approve 1 change')
  expect(client.getQueryState(key)?.isInvalidated).toBe(false)
  expect(approvals).toHaveLength(0)
  await user.click(sheet.getByText('The node’s words'))
  expect(sheet.getByText(/^units\[mobile\]/)).toBeVisible()
  fireEvent.click(approve)
  fireEvent.click(approve)
  expect(await sheet.findByText('Changes approved.')).toBeVisible()
  expect(approvals).toHaveLength(1)
  await waitFor(() => expect(client.getQueryState(key)?.isInvalidated).toBe(true))
  expect(approvals[0]!.approval.signer).toBe(TEST_DEVICE_ID)
  expect(calls.every((line) => !line.includes('?'))).toBe(true)
  await user.click(await button('Done'))
  expect(screen.queryByText('1 change')).toBeNull()
})

it.each(['hardware', 'extra', 'malformed', 'later'] as const)('never offers approval on %s and lets the user undo', async (option) => {
  const { sheet, approvals, calls, user } = await check(option)
  await sheet.findByRole('alert')
  expect(sheet.queryByText('Approve 1 change')).toBeNull()
  if (option === 'extra') expect(sheet.getByText('agents: remove []')).toBeVisible()
  if (option === 'later') expect(calls.every((call) => call.startsWith('GET'))).toBe(true)
  await user.click(await button('Undo changing mobile'))
  expect(screen.queryByText('1 change')).toBeNull()
  expect(approvals).toHaveLength(0)
})

it('rebuilds only after the viewer asks, preserving the list and requiring another review and confirmation', async () => {
  const { user, calls, approvals } = await check('later')
  await user.click(await button('Rebuild draft'))
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  expect(calls.every((call) => call.startsWith('GET'))).toBe(true)
  expect(await button('Undo adding Mobile')).toBeVisible()
  await user.click(await button('Check'))
  expect(await button('Approve 1 change')).toBeVisible()
  expect(approvals).toHaveLength(0)
})

it('closing on a lost response never repeats the approval, even after checking again', async () => {
  const { sheet, user, approvals } = await check('lost')
  await user.click(await button('Approve 1 change'))
  expect(await sheet.findByRole('alert')).toHaveTextContent(/may have received/)
  await user.click(await button('Cancel'))
  await user.click(await button('Check'))
  expect(await button('Approve 1 change')).toBeVisible()
  expect(approvals).toHaveLength(1)
})

it('preserves a refusal without another approval', async () => {
  const { sheet, user, approvals } = await check('refuse')
  await user.click(await button('Approve 1 change'))
  expect(await sheet.findByRole('alert')).toHaveTextContent(/could not be approved/)
  expect(approvals).toHaveLength(1)
  expect(sheet.queryByText('Approve 1 change')).toBeNull()
})

it('keeps all changes and the locally computed code up while waiting, polling only the status', async () => {
  const { sheet, calls, user, approvals } = await check('presence')
  await user.click(await button('Approve 1 change'))
  expect(await sheet.findByText(/Compare the code on Studio Mac/)).toBeVisible()
  await user.keyboard('{Escape}')
  expect(sheet.getByText(draftCode(await digestOf(approvals[0]!.draft)))).toBeVisible()
  expect(sheet.getByText(/^units\[mobile\]/)).toBeVisible()
  expect(sheet.queryByRole('button')).toBeNull()
  await waitFor(() => expect(sheet.getByText('Changes approved.')).toBeVisible(), { timeout: 5000 })
  expect(calls.slice(0, -1).every((line) => line.endsWith('?presence=screen'))).toBe(true)
  expect(calls.at(-1)).toBe('GET /api/orgs/acme/draft/asked/' + approvals[0]!.approval.body.once)
  expect(approvals).toHaveLength(1)
})
