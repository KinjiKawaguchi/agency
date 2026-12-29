import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Custody, DeviceList } from '@/api/clientApi'
import { DEVICES_KEY } from '@/api/queries'
import { createApiClient } from '@/api/client'
import { currentQueryClient, renderApp } from '@/test/render'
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

/** Presses the button that approves in the head, which opens its menu, and the one in the menu, which reads the change. */
async function askToApprove(user: ReturnType<typeof userEvent.setup>, words = { head: 'Approve', menu: 'Approve here' }): Promise<void> {
  await user.click(await screen.findByRole('button', { name: words.head }))
  await user.click(screen.getByRole('button', { name: words.menu }))
}
/** The command that signs on the root key's node, under the change that is open. */
const command = (): Element | null => document.querySelector('.change-command')
const sheetNow = (): HTMLElement | null => screen.queryByRole('dialog', { name: 'Approve this change' })

describe('approving a held change from this browser', () => {
  it('reads the change from the root’s node, shows its fields, and signs it only once the owner confirms', async () => {
    const { user } = await opened()
    await screen.findByRole('button', { name: 'Approve' })
    // Where it is approved here, the command of the root key's node is not another way beside it.
    expect(command()).toBeNull()
    await askToApprove(user)
    const sheet = await screen.findByRole('dialog', { name: 'Approve this change' })
    // Every field the approval names, as the node holds it: the kind in the page's words, the unit and KPI by their ids.
    const fields = sheet.querySelector('dl') as HTMLElement
    expect(fields).toHaveTextContent('ChangeTake a target off')
    expect(fields).toHaveTextContent('Unitapp')
    expect(fields).toHaveTextContent('KPIactivation')
    expect(fields).toHaveTextContent('Memberalice')
    expect(within(sheet).queryByText(/take the target for/)).not.toBeInTheDocument()
    await user.click(within(sheet).getByRole('button', { name: 'Approve' }))
    expect((await screen.findByText('The root’s node signed the change as version 3 of Acme.')).closest('[role="status"]')).not.toBeNull()
    expect(command()).toBeNull()
    expect(screen.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
  })

  it('withdraws an open confirmation if the device can no longer approve', async () => {
    const { user } = await opened()
    await askToApprove(user)
    await screen.findByRole('dialog', { name: 'Approve this change' })
    currentQueryClient().setQueryData<DeviceList>(DEVICES_KEY, (list) => list && ({
      ...list,
      orgs: list.orgs.map((org) => ({ ...org, devices: org.devices.map((device) => ({ ...device, custody: 'file' as const })) })),
    }))
    await waitFor(() => expect(command()).toHaveTextContent('agency root-sign'))
    expect(sheetNow()).toBeNull()
    expect(screen.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
  })

  it('signs nothing when the owner cancels', async () => {
    const { user } = await opened()
    await askToApprove(user)
    await user.click(within(await screen.findByRole('dialog', { name: 'Approve this change' })).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
    // The menu went with the sheet: the keyboard is on the button that opened it.
    expect(screen.getByRole('button', { name: 'Approve' })).toHaveFocus()
    expect(screen.queryByText(/signed the change/)).not.toBeInTheDocument()
  })

  it('is not offered toward a node that does not take approvals: the command stays the way to sign', async () => {
    await opened({ rootApprovals: false })
    expect(command()).toHaveTextContent('agency root-sign')
    expect(screen.getByText('This change cannot be approved from this browser.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
  })

  it('says that a change that puts a key in the org needs a device whose key the hardware keeps, and offers no button', async () => {
    await opened({ change: ADD_DEVICE })
    expect(await screen.findByText(/needs a device whose key the hardware keeps/)).toBeInTheDocument()
    expect(command()).toHaveTextContent('agency root-sign')
    expect(screen.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
  })

  it('opens no sheet when the root’s node says the change needs the hardware, as for removing a phone', async () => {
    const { user } = await opened({ termsCustody: 'hardware' })
    await askToApprove(user)
    expect(await screen.findByText(/needs a device whose key the hardware keeps/)).toBeInTheDocument()
    expect(sheetNow()).toBeNull()
  })

  it('is not offered from a browser whose key the org lists as a file key', async () => {
    await opened({ deviceCustody: 'file' })
    expect(await screen.findByText(/needs a device whose key the hardware keeps/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
  })

  it('says the node’s refusal in its own words, and reads the change again on a retry', async () => {
    const { user } = await opened({ refuseApprovalsWith: { status: 409, message: 'Approvals are off for acme.' } })
    await askToApprove(user)
    expect(await screen.findByRole('alert')).toHaveTextContent('The root’s node did not take the approval: “Approvals are off for acme.”')
    expect(sheetNow()).toBeNull()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeEnabled()
    // It is said once, and stays said over the change when the menu is closed.
    expect(screen.getAllByRole('alert')).toHaveLength(1)
    await user.click(screen.getByRole('button', { name: 'Approve' }))
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument()
    expect(screen.getByRole('alert')).toHaveTextContent('Approvals are off for acme.')
    // The way that is left.
    expect(command()).toHaveTextContent('agency root-sign')
  })

  it('says it in Japanese, with the glossary’s words', async () => {
    const { user } = await opened({ locale: 'ja' })
    await askToApprove(user, { head: '承認する', menu: 'ここで承認する' })
    const sheet = await screen.findByRole('dialog', { name: 'この変更を承認する' })
    expect(sheet).toHaveTextContent('チーム「app」から、KPI「activation」の目標を外す')
    expect(sheet).toHaveTextContent('変更目標を外す')
    await user.click(within(sheet).getByRole('button', { name: '承認する' }))
    expect(await screen.findByText('組織の鍵を持つノードが、変更を Acme のバージョン 3 として署名しました。')).toBeInTheDocument()
  })
})

const MEMBER = { member: 'bob', device: 'd-1234' }
/** Every kind of change the page words, with its sentence and whether a browser's own key may be offered to approve it. */
const KINDS: readonly (readonly [kind: string, fields: object, words: string, isForBrowser: boolean])[] = [
  ['addMember', { member: 'carol', label: 'Carol' }, '組織のメンバー Carol（carol）の追加', false],
  ['claimSeat', { member: 'dave', label: 'iPhone' }, 'まだ参加していない人 dave を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）', false],
  ['addDevice', { member: 'bob', label: 'iPhone' }, 'bob のブラウザやアプリ「iPhone」の登録', false],
  ['removeDevice', MEMBER, 'bob のブラウザやアプリ d-1234 の登録解除', true],
  ['renameDevice', { ...MEMBER, label: 'Work' }, 'bob のブラウザやアプリ d-1234 の名前を「Work」に変える', true],
  ['setAim', { team: 't-1', epic: 'P-12', kpi: 'k-1' }, 'チーム「t-1」の方針で、プロジェクト「P-12」の狙いを KPI「k-1」にする', true],
  ['clearAim', { team: 't-1', epic: 'P-12', kpi: 'k-1' }, 'チーム「t-1」の方針から、プロジェクト「P-12」の KPI「k-1」への狙いを外す', true],
  ['setTarget', { unit: 'u-1', kpi: 'k-1', value: '500', by: '2026-12-31' }, 'チーム「u-1」の KPI「k-1」の目標を、2026-12-31 までに 500 にする', true],
  ['clearTarget', { unit: 'u-1', kpi: 'k-1' }, 'チーム「u-1」から、KPI「k-1」の目標を外す', true],
  ['setUnitBudget', { unit: 'u-1', weeklyBudgetUsd: 800 }, 'チーム「u-1」の週次予算を 800 米ドルにする', false],
  ['clearUnitBudget', { unit: 'u-1', what: 'clear weekly budget of unit u-1' }, 'clear weekly budget of unit u-1', false],
  ['setTalkCustody', { team: 't-1', custody: ['hardware'] }, 'チーム「t-1」のエージェントに書けるのを、鍵をハードウェアに置くブラウザやアプリだけにする', true],
]

describe('every kind of change the page words, opened', () => {
  const open = async (kind: string, fields: object, deviceCustody: Custody): Promise<HTMLElement> => {
    const node = createTestNode({ rootChanges: [{ id: 'held-1', org: 'acme', what: kind, receivedAt: AGO, kind, ...fields }] as never, rootApprovals: true, deviceCustody })
    renderApp({ node, path: '/desk?item=sign%3Aheld-1', enrolled: true, locale: 'ja' })
    return screen.findByRole('article')
  }

  it.each(KINDS)('says %s whole, and offers the approval to a key the hardware keeps', async (kind, fields, words) => {
    const change = await open(kind, fields, 'hardware')
    expect(await within(change).findByText(words, { selector: 'p' })).toBeInTheDocument()
    expect(await within(change).findByRole('button', { name: '承認する' })).toBeEnabled()
  })

  it.each(KINDS)('offers the approval of %s to a browser’s key only where it is one a browser may give', async (kind, fields, _, isForBrowser) => {
    const change = await open(kind, fields, 'browser')
    if (isForBrowser) expect(await within(change).findByRole('button', { name: '承認する' })).toBeEnabled()
    else expect(await within(change).findByText(/鍵をハードウェアに置くブラウザやアプリが必要です/)).toBeInTheDocument()
    expect(within(change).queryAllByRole('button', { name: '承認する' })).toHaveLength(isForBrowser ? 1 : 0)
  })

  it.each([
    ['addKpi', { newKpi: { label: 'Sign-ups', goodWhen: 'higher', unit: 'count' } }, '組織の KPI「Sign-ups」を足す（単位: 件、高いほどよい）'],
    ['unitChange', { member: 'bot-1', unit: 'u-1', changes: ['add member erin (Erin)'] }, 'エージェント bot-1 がチーム「u-1」で変えた内容への署名: add member erin (Erin)'],
  ])('says %s whole, which no device approves, with the command that signs it', async (kind, fields, words) => {
    const change = await open(kind, fields, 'hardware')
    expect(await within(change).findByText(words, { selector: 'p' })).toBeInTheDocument()
    expect(command()).toHaveTextContent('agency root-sign')
    expect(within(change).getByText('この変更は、このブラウザからは承認できません。')).toBeInTheDocument()
    expect(within(change).queryByRole('button', { name: '承認する' })).not.toBeInTheDocument()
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
  await screen.findByRole('button', { name: 'Approve' })
  const openSecond = async (): Promise<void> => {
    await user.click(screen.getAllByRole('option', { name: /Signed on the root key’s node/ }).find((card) => card.textContent?.includes('made-up-kpi') === true) as HTMLElement)
    await waitFor(() => expect(screen.getByRole('heading', { level: 2, name: /made-up-kpi/ })).toBeInTheDocument())
  }
  const signedByNode = async (): Promise<number> => ((await (await node.handle(new Request('http://mock.local/api/me'))).json()) as { rootApprovals: unknown[] }).rootApprovals.length
  return { user, openSecond, signedByNode }
}

const approve = async (user: ReturnType<typeof userEvent.setup>): Promise<void> => {
  await askToApprove(user)
  await user.click(within(await screen.findByRole('dialog', { name: 'Approve this change' })).getByRole('button', { name: 'Approve' }))
}

describe('the command under a change, before it is known whether this browser may approve it', () => {
  /** The desk with a change open, and the node's list of devices held back or failing. */
  const openWith = (devices: () => Promise<Response>): void => {
    const node = createTestNode({ rootChanges: [CLEAR_TARGET] as never, rootApprovals: true, deviceCustody: 'browser' })
    const client = createApiClient((request) => (pathOf(request) === '/api/devices' ? devices() : node.handle(request)))
    renderApp({ node, client, path: '/desk?item=sign%3Aheld-1', enrolled: true, locale: 'en' })
  }

  it('is not drawn while that is being read, so that it does not come and go', async () => {
    openWith(() => new Promise(() => undefined))
    await screen.findByRole('article')
    expect(command()).toBeNull()
    expect(screen.queryByText('This change cannot be approved from this browser.')).not.toBeInTheDocument()
  })

  it('is drawn where that could not be read: it is the way that is left', async () => {
    openWith(() => Promise.resolve(new Response('{"error":"no"}', { status: 403, headers: { 'content-type': 'application/json' } })))
    await waitFor(() => expect(command()).toHaveTextContent('agency root-sign'), { timeout: 6000 })
    expect(screen.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument()
    // What could not be read tells nothing of this browser.
    expect(screen.queryByText('This change cannot be approved from this browser.')).not.toBeInTheDocument()
  })
})

describe('the approval of one held change', () => {
  it('does not say of another change that it was signed', async () => {
    const { user, openSecond } = await openedBehind([CLEAR_TARGET, SECOND_TARGET], (request, answer) => answer(request))
    await approve(user)
    await screen.findByText(/signed the change as version 3/)
    await openSecond()
    expect(screen.queryByText(/signed the change as version/)).not.toBeInTheDocument()
    expect(await screen.findByRole('button', { name: 'Approve' })).toBeEnabled()
  })

  it('opens no sheet of one change over another', async () => {
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => { release = resolve })
    let asked = 0
    const { user, openSecond } = await openedBehind([CLEAR_TARGET, SECOND_TARGET], async (request, answer) => {
      if (pathOf(request).endsWith('/held-1/approval')) { asked += 1; await held }
      return answer(request)
    })
    await askToApprove(user)
    await waitFor(() => expect(asked).toBe(1))
    await openSecond()
    release()
    // Time for the terms to arrive and a sheet to open, if one were to.
    await new Promise((resolve) => setTimeout(resolve, 500))
    expect(sheetNow()).toBeNull()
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
    await askToApprove(user)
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
    await askToApprove(user)
    expect(await screen.findByRole('button', { name: 'Try again' }, { timeout: 6000 })).toBeInTheDocument()
    expect(sheetNow()).toBeNull()
  })
})
