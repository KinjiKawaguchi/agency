import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Custody } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const AGO = new Date(Date.now() - 5 * 60_000).toISOString()
/** A target taken off a unit: a change a browser may approve (the node's table, `rank_needed`). */
const CLEAR_TARGET = { id: 'held-1', org: 'acme', kind: 'clearTarget', member: 'alice', unit: 'app', kpi: 'activation', what: 'take the target for "activation" off unit "app"', receivedAt: AGO }
/** A device added: only a key the hardware keeps approves it. */
const ADD_DEVICE = { id: 'held-2', org: 'acme', kind: 'addDevice', member: 'alice', label: 'Phone', device: 'd-0011aabbccdd', key: 'p256:AAAA', keyCustody: 'hardware', what: 'add device Phone for alice', receivedAt: AGO }

type Options = { change?: object; rootApprovals?: boolean; deviceCustody?: Custody; locale?: 'en' | 'ja'; refuseApprovalsWith?: { status: number; message: string }; termsCustody?: Custody }

/** The desk of a root's node that holds one change, with that change opened; `termsCustody` puts another custody in the node's terms, as for a device kept in the hardware. */
async function opened({ change = CLEAR_TARGET, rootApprovals = true, deviceCustody = 'browser', locale = 'en', refuseApprovalsWith, termsCustody }: Options = {}) {
  const node = createTestNode({ rootChanges: [change] as never, rootApprovals, deviceCustody, ...(refuseApprovalsWith === undefined ? {} : { refuseApprovalsWith }) })
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (termsCustody === undefined || !new URL(request.url, 'http://mock.local').pathname.endsWith('/approval')) return answer
    return new Response(JSON.stringify({ ...((await answer.json()) as object), custody: termsCustody }), { headers: { 'content-type': 'application/json' } })
  })
  renderApp({ node, client, path: '/desk', enrolled: true, locale })
  const user = userEvent.setup()
  await user.click(await screen.findByRole('option', { name: locale === 'ja' ? /組織の鍵のノードで署名します/ : /Signed on the root key’s node/ }))
  await screen.findByRole('heading', { level: 2, name: locale === 'ja' ? /KPI|チーム/ : /take the target|Add device/ })
  return { node, user }
}

describe('approving a held change from this browser', () => {
  it('reads the change from the root’s node, shows its fields, and signs it only once the owner confirms', async () => {
    const { user } = await opened()
    await user.click(await screen.findByRole('button', { name: 'Approve here' }))
    const sheet = await screen.findByRole('dialog', { name: 'Approve this change' })
    // Every field the approval names, as the node holds it: the kind in the page's words, the unit and KPI by their ids.
    const fields = sheet.querySelector('dl') as HTMLElement
    expect(fields).toHaveTextContent('ChangeTake a target off')
    expect(fields).toHaveTextContent('Unitapp')
    expect(fields).toHaveTextContent('KPIactivation')
    expect(fields).toHaveTextContent('Memberalice')
    expect(within(sheet).queryByText(/take the target for/)).not.toBeInTheDocument()
    await user.click(within(sheet).getByRole('button', { name: 'Approve' }))
    expect(await screen.findByText('The root’s node signed the change as version 3 of Acme.')).toHaveAttribute('role', 'status')
  })

  it('signs nothing when the owner cancels', async () => {
    const { user } = await opened()
    await user.click(await screen.findByRole('button', { name: 'Approve here' }))
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    expect(screen.getByRole('button', { name: 'Approve here' })).toBeEnabled()
    expect(screen.queryByText(/signed the change/)).not.toBeInTheDocument()
  })

  it('is not offered toward a node that does not take approvals: the command stays the way to sign', async () => {
    await opened({ rootApprovals: false })
    expect(screen.getAllByText('agency root-sign').length).toBeGreaterThan(0)
    expect(screen.queryByRole('button', { name: 'Approve here' })).not.toBeInTheDocument()
  })

  it('says that a change that puts a key in the org needs a device whose key the hardware keeps, and offers no button', async () => {
    await opened({ change: ADD_DEVICE })
    expect(await screen.findByText(/needs a device whose key the hardware keeps/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Approve here' })).not.toBeInTheDocument()
  })

  it('opens no sheet when the root’s node says the change needs the hardware, as for removing a phone', async () => {
    const { user } = await opened({ termsCustody: 'hardware' })
    await user.click(await screen.findByRole('button', { name: 'Approve here' }))
    expect(await screen.findByText(/needs a device whose key the hardware keeps/)).toBeInTheDocument()
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('is not offered from a browser whose key the org lists as a file key', async () => {
    await opened({ deviceCustody: 'file' })
    expect(await screen.findByText(/needs a device whose key the hardware keeps/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Approve here' })).not.toBeInTheDocument()
  })

  it('says the node’s refusal in its own words, and reads the change again on a retry', async () => {
    const { user } = await opened({ refuseApprovalsWith: { status: 409, message: 'Approvals are off for acme.' } })
    await user.click(await screen.findByRole('button', { name: 'Approve here' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The root’s node did not take the approval: “Approvals are off for acme.”')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeEnabled()
  })

  it('says it in Japanese, with the glossary’s words', async () => {
    const { user } = await opened({ locale: 'ja' })
    await user.click(await screen.findByRole('button', { name: 'ここで承認する' }))
    const sheet = await screen.findByRole('dialog', { name: 'この変更を承認する' })
    expect(sheet).toHaveTextContent('チーム「app」から、KPI「activation」の目標を外す')
    expect(sheet).toHaveTextContent('変更目標を外す')
    await user.click(within(sheet).getByRole('button', { name: '承認する' }))
    expect(await screen.findByText('組織の鍵を持つノードが、変更を Acme のバージョン 3 として署名しました。')).toBeInTheDocument()
  })
})

const SECOND_TARGET = { ...CLEAR_TARGET, id: 'held-3', kpi: 'made-up-kpi', what: 'take the target for "made-up-kpi" off unit "app"' }

type Answer = (request: Request) => Promise<Response>
const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname

/** The desk of a root's node that holds these changes, with the first one opened; `between` stands between the page and the node. */
async function openedBehind(changes: readonly object[], between: (request: Request, answer: Answer) => Promise<Response>) {
  const node = createTestNode({ rootChanges: changes as never, rootApprovals: true, deviceCustody: 'browser' })
  const client = createApiClient((request) => between(request, (one) => node.handle(one)))
  renderApp({ node, client, path: '/desk', enrolled: true, locale: 'en' })
  const user = userEvent.setup()
  const cards = await screen.findAllByRole('option', { name: /Signed on the root key’s node/ })
  expect(cards).toHaveLength(changes.length)
  await user.click(cards.find((card) => card.textContent?.includes('made-up-kpi') !== true) as HTMLElement)
  await screen.findByRole('button', { name: 'Approve here' })
  const openSecond = async (): Promise<void> => {
    await user.click(screen.getAllByRole('option', { name: /Signed on the root key’s node/ }).find((card) => card.textContent?.includes('made-up-kpi') === true) as HTMLElement)
    await waitFor(() => expect(screen.getByRole('heading', { level: 2, name: /made-up-kpi/ })).toBeInTheDocument())
  }
  const signedByNode = async (): Promise<number> => ((await (await node.handle(new Request('http://mock.local/api/me'))).json()) as { rootApprovals: unknown[] }).rootApprovals.length
  return { user, openSecond, signedByNode }
}

const approve = async (user: ReturnType<typeof userEvent.setup>): Promise<void> => {
  await user.click(screen.getByRole('button', { name: 'Approve here' }))
  await user.click(within(await screen.findByRole('dialog', { name: 'Approve this change' })).getByRole('button', { name: 'Approve' }))
}

describe('the approval of one held change', () => {
  it('does not say of another change that it was signed', async () => {
    const { user, openSecond } = await openedBehind([CLEAR_TARGET, SECOND_TARGET], (request, answer) => answer(request))
    await approve(user)
    await screen.findByText(/signed the change as version 3/)
    await openSecond()
    expect(screen.queryByText(/signed the change as version/)).not.toBeInTheDocument()
    expect(await screen.findByRole('button', { name: 'Approve here' })).toBeEnabled()
  })

  it('opens no sheet of one change over another', async () => {
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => { release = resolve })
    let asked = 0
    const { user, openSecond } = await openedBehind([CLEAR_TARGET, SECOND_TARGET], async (request, answer) => {
      if (pathOf(request).endsWith('/held-1/approval')) { asked += 1; await held }
      return answer(request)
    })
    await user.click(screen.getByRole('button', { name: 'Approve here' }))
    await waitFor(() => expect(asked).toBe(1))
    await openSecond()
    release()
    // Time for the terms to arrive and a sheet to open, if one were to.
    await new Promise((resolve) => setTimeout(resolve, 500))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it.each([
    ['the connection is lost', () => { throw new TypeError('Failed to fetch') }],
    ['a proxy answers 502', () => new Response('{"error":"bad gateway"}', { status: 502, headers: { 'content-type': 'application/json' } })],
    ['the answer cannot be read', () => new Response('{}', { headers: { 'content-type': 'application/json' } })],
  ])('does not say that nothing was approved where the node signed and %s', async (_, lose) => {
    const { user, signedByNode } = await openedBehind([CLEAR_TARGET], async (request, answer) => {
      const given = await answer(request)
      return pathOf(request).endsWith('/approve') ? lose() : given
    })
    await approve(user)
    const alert = await screen.findByRole('alert', {}, { timeout: 6000 })
    // The control: the node did sign.
    expect(await signedByNode()).toBe(1)
    expect(alert).toHaveTextContent('It is not known whether the approval arrived. Read the held changes again.')
  })

  it('says that nothing was approved where the change could not be read, as nothing was sent', async () => {
    const { user } = await openedBehind([CLEAR_TARGET], async (request, answer) => {
      if (pathOf(request).endsWith('/approval')) throw new TypeError('Failed to fetch')
      return answer(request)
    })
    await user.click(screen.getByRole('button', { name: 'Approve here' }))
    expect(await screen.findByRole('alert', {}, { timeout: 6000 })).toHaveTextContent('The root’s node could not be asked. Nothing was approved.')
  })

  it.each([
    ['another org', (terms: { change: object }) => ({ ...terms, org: 'other', change: { ...terms.change, org: 'other' } })],
    ['another change', (terms: { change: object }) => ({ ...terms, change: { ...terms.change, id: 'held-9' } })],
  ])('opens no sheet for an answer about %s than it asked for', async (_, swap) => {
    const { user } = await openedBehind([CLEAR_TARGET], async (request, answer) => {
      const given = await answer(request)
      if (!pathOf(request).endsWith('/approval')) return given
      return new Response(JSON.stringify(swap((await given.json()) as { change: object })), { headers: { 'content-type': 'application/json' } })
    })
    await user.click(screen.getByRole('button', { name: 'Approve here' }))
    expect(await screen.findByRole('button', { name: 'Try again' }, { timeout: 6000 })).toBeInTheDocument()
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })
})
