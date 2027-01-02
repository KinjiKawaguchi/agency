import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const WHAT = 'host seat s1 ("Dana") as a member, with device "iPhone" (d1)'
const CLAIM = { id: 'held-1', org: 'acme', kind: 'claimSeat', member: 's1', label: 'iPhone', device: 'd1', key: 'p256:AAAA', keyCustody: 'hardware', what: WHAT, receivedAt: new Date(Date.now() - 300_000).toISOString() }
const wordsOf = (seat: string): string => `まだ参加していない人${seat}を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）`
const BY_NAME = wordsOf('「Dana」')
const BY_NAME_AND_ID = wordsOf('「Dana」（s1）')
const BY_ID = wordsOf(' s1 ')
/** The version that the mock node's terms say the change is signed after. */
const APPROVED_AFTER = 2

interface Listed { id: string; label: string }
type Answer = () => Response | Promise<Response>
const answerOf = (fields: object): Response =>
  new Response(JSON.stringify({ org: 'acme', version: APPROVED_AFTER, people: [], teams: [], ...fields }), { headers: { 'content-type': 'application/json' } })
const definition = (...seats: Listed[]): Response => answerOf({ seats })
const failed = (): Response => new Response('{"error":"no"}', { status: 403, headers: { 'content-type': 'application/json' } })

/** The inbox with the seat's change open; `answer` is the node's definition of the org. The orgs whose definition was asked for are kept. */
async function opened(answer: Answer, locale: 'en' | 'ja' = 'ja', change: object = CLAIM) {
  const asked: string[] = []
  const node = createTestNode({ rootChanges: [change] as never, rootApprovals: true, deviceCustody: 'hardware', moreOrgs: true })
  const client = createApiClient((request) => {
    const org = /^\/api\/orgs\/([^/]+)$/.exec(new URL(request.url, 'http://mock.local').pathname)?.[1]
    if (org === undefined) return node.handle(request)
    asked.push(org)
    return Promise.resolve(answer())
  })
  renderApp({ node, client, path: '/desk?item=sign%3Aheld-1', enrolled: true, locale })
  return { user: userEvent.setup(), asked, detail: await screen.findByRole('article') }
}

async function openSheet(user: ReturnType<typeof userEvent.setup>, words = { head: '承認する', menu: 'ここで承認する', title: 'この変更を承認する' }): Promise<HTMLElement> {
  await user.click(await screen.findByRole('button', { name: words.head }))
  await user.click(screen.getByRole('button', { name: words.menu }))
  return screen.findByRole('dialog', { name: words.title })
}
/** The sentence over the fields of the sheet, and the id as the field it always is. */
const sentenceOf = (sheet: HTMLElement): string | null | undefined => sheet.querySelector('.inbox-summary-box span')?.textContent
const expectIdField = (sheet: HTMLElement): void => expect(within(sheet.querySelector('dl') as HTMLElement).getByText('s1')).toBeInTheDocument()

describe('the seat in a change that waits for the signature (agency#5562)', () => {
  it('has its name alone in the list and the detail, and its name and its id on the sheet', async () => {
    const { user, asked, detail } = await opened(() => definition({ id: 's1', label: 'Dana' }, { id: 's2', label: 'Erin' }))
    expect(await within(detail).findByText(BY_NAME, { selector: 'p' })).toBeInTheDocument()
    expect(await screen.findByRole('option', { name: /「Dana」を、/ })).toBeInTheDocument()
    const sheet = await openSheet(user)
    expect(sentenceOf(sheet)).toBe(BY_NAME_AND_ID)
    expectIdField(sheet)
    // The viewer is in more orgs than the one the change is of.
    expect(new Set(asked)).toEqual(new Set(['acme']))
  })

  it.each<[string, string, object]>([
    ['another seat has the same', 'Dana', { seats: [{ id: 's1', label: 'Dana' }, { id: 's2', label: ' Dana ' }] }],
    ['a member has the same', 'Dana', { seats: [{ id: 's1', label: 'Dana' }], people: [{ id: 'dana', account: 'dana', label: 'Dana' }] }],
    ['an external party has the same', 'Dana', { seats: [{ id: 's1', label: 'Dana' }], externals: [{ id: 'e1', label: 'Dana' }] }],
    ['it imitates the name and the id of another seat', 'Dana」（s2）', { seats: [{ id: 's1', label: 'Dana」（s2）' }, { id: 's2', label: 'Dana' }] }],
  ])('has its id beside the name in the list, the detail and the sheet where %s', async (_, name, fields) => {
    const { user, detail } = await opened(() => answerOf(fields))
    const words = wordsOf(`「${name}」（s1）`)
    expect(await within(detail).findByText(words, { selector: 'p' })).toBeInTheDocument()
    expect((await screen.findByRole('option', { name: /まだ参加していない人/ })).textContent).toContain(`「${name}」（s1）を、`)
    expect(sentenceOf(await openSheet(user))).toBe(words)
  })

  it.each<[string, Answer]>([
    ['could not be read', failed],
    ['has no such seat', () => definition({ id: 's2', label: 'Dana' })],
  ])('is said by its id where the definition %s', async (_, answer) => {
    const { user, detail } = await opened(answer)
    expect(await within(detail).findByText(BY_ID, { selector: 'p' }, { timeout: 6000 })).toBeInTheDocument()
    const sheet = await openSheet(user)
    expect(sentenceOf(sheet)).toBe(BY_ID)
    expectIdField(sheet)
  })

  it('keeps nobody waiting for the definition, and keeps the id on a sheet that was opened before it came', async () => {
    let arrive: (answer: Response) => void = () => undefined
    const { user, detail } = await opened(() => new Promise((resolve) => { arrive = resolve }))
    const sheet = await openSheet(user)
    expect(sentenceOf(sheet)).toBe(BY_ID)
    expect(within(sheet).getByRole('button', { name: '承認する' })).toBeEnabled()
    arrive(definition({ id: 's1', label: 'Dana' }))
    // The control: the name has come to the detail behind the sheet.
    expect(await within(detail).findByText(BY_NAME, { selector: 'p' })).toBeInTheDocument()
    expect(sentenceOf(sheet)).toBe(BY_ID)
  })

  it.each([
    ['an earlier version', APPROVED_AFTER - 1],
    ['a later version', APPROVED_AFTER + 1],
    ['a version that the answer does not tell', undefined],
  ])('has its id alone on a sheet whose names are of %s than the approval is for, also once the right one has come', async (_, version) => {
    let current: Answer = () => answerOf({ version, seats: [{ id: 's1', label: 'Erin' }] })
    const { user, detail } = await opened(() => current())
    await within(detail).findByText(wordsOf('「Erin」'), { selector: 'p' })
    const sheet = await openSheet(user)
    expect(sentenceOf(sheet)).toBe(BY_ID)
    expectIdField(sheet)
    // The seat was renamed in the version that the approval is for.
    current = () => definition({ id: 's1', label: 'Dana' })
    await refreshQueries(['org-definition'])
    expect(await within(detail).findByText(BY_NAME, { selector: 'p' })).toBeInTheDocument()
    expect(sentenceOf(sheet)).toBe(BY_ID)
  })

  it('keeps the name of the version the approval is for when the seat is renamed while the sheet is open', async () => {
    let current: Answer = () => definition({ id: 's1', label: 'Dana' })
    const { user, detail } = await opened(() => current())
    await within(detail).findByText(BY_NAME, { selector: 'p' })
    const sheet = await openSheet(user)
    current = () => answerOf({ version: APPROVED_AFTER + 1, seats: [{ id: 's1', label: 'Erin' }] })
    await refreshQueries(['org-definition'])
    expect(await within(detail).findByText(wordsOf('「Erin」'), { selector: 'p' })).toBeInTheDocument()
    expect(sentenceOf(sheet)).toBe(BY_NAME_AND_ID)
  })

  it('leaves the sentence of another kind to the definition, which it waits for as before', async () => {
    let arrive: (answer: Response) => void = () => undefined
    const clearTarget = { id: 'held-1', org: 'acme', kind: 'clearTarget', member: 'alice', unit: 'app', kpi: 'k-1', what: 'take the target off', receivedAt: CLAIM.receivedAt }
    const { user } = await opened(() => new Promise((resolve) => { arrive = resolve }), 'ja', clearTarget)
    const sheet = await openSheet(user)
    expect(sentenceOf(sheet)).toBeUndefined()
    arrive(answerOf({ version: APPROVED_AFTER - 1, kpis: [{ id: 'k-1', label: 'Sign-ups' }] }))
    await waitFor(() => expect(sentenceOf(sheet)).toBe('チーム「app」から、KPI「Sign-ups」の目標を外す'))
  })

  it('is said in English by the node’s own sentence, and the sheet has the fields alone', async () => {
    const { user, asked, detail } = await opened(() => definition({ id: 's1', label: 'Erin' }), 'en')
    await waitFor(() => expect(asked).toContain('acme'))
    expect(await within(detail).findByText(WHAT, { selector: 'p' })).toBeInTheDocument()
    const sheet = await openSheet(user, { head: 'Approve', menu: 'Approve here', title: 'Approve this change' })
    expect(sentenceOf(sheet)).toBeUndefined()
    expectIdField(sheet)
  })
})
