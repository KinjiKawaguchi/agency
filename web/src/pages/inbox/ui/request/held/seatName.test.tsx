import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const WHAT = 'host seat s1 ("Dana") as a member, with device iPhone (d1)'
const CLAIM = { id: 'held-1', org: 'acme', kind: 'claimSeat', member: 's1', label: 'iPhone', device: 'd1', key: 'p256:AAAA', keyCustody: 'hardware', what: WHAT, receivedAt: new Date(Date.now() - 300_000).toISOString() }
const BY_NAME = 'まだ参加していない人「Dana」を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）'
const BY_ID = 'まだ参加していない人 s1 を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）'

interface Seat { id: string; label: string }
type Answer = () => Response | Promise<Response>
const definition = (...seats: Seat[]): Response => new Response(JSON.stringify({ org: 'acme', people: [], teams: [], seats }), { headers: { 'content-type': 'application/json' } })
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
  it('has its name in the list, the detail and the sheet, and its id as a field of the sheet', async () => {
    const { user, asked, detail } = await opened(() => definition({ id: 's1', label: 'Dana' }, { id: 's2', label: 'Erin' }))
    expect(await within(detail).findByText(BY_NAME, { selector: 'p' })).toBeInTheDocument()
    expect(await screen.findByRole('option', { name: /「Dana」/ })).toBeInTheDocument()
    const sheet = await openSheet(user)
    expect(sentenceOf(sheet)).toBe(BY_NAME)
    expectIdField(sheet)
    // The viewer is in more orgs than the one the change is of.
    expect(new Set(asked)).toEqual(new Set(['acme']))
  })

  it('has its id beside the name where another seat has the same', async () => {
    const { user, detail } = await opened(() => definition({ id: 's1', label: 'Dana' }, { id: 's2', label: ' Dana ' }))
    const words = BY_NAME.replace('」を', '」（s1）を')
    expect(await within(detail).findByText(words, { selector: 'p' })).toBeInTheDocument()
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

  it('keeps the name a sheet was opened with when the seat is renamed', async () => {
    let label = 'Dana'
    const { user, detail } = await opened(() => definition({ id: 's1', label }))
    await within(detail).findByText(BY_NAME, { selector: 'p' })
    const sheet = await openSheet(user)
    label = 'Erin'
    await refreshQueries(['org-definition'])
    expect(await within(detail).findByText(BY_NAME.replace('Dana', 'Erin'), { selector: 'p' })).toBeInTheDocument()
    expect(sentenceOf(sheet)).toBe(BY_NAME)
  })

  it('leaves the sentence of another kind to the definition, which it waits for as before', async () => {
    let arrive: (answer: Response) => void = () => undefined
    const clearTarget = { id: 'held-1', org: 'acme', kind: 'clearTarget', member: 'alice', unit: 'app', kpi: 'k-1', what: 'take the target off', receivedAt: CLAIM.receivedAt }
    const { user } = await opened(() => new Promise((resolve) => { arrive = resolve }), 'ja', clearTarget)
    const sheet = await openSheet(user)
    expect(sentenceOf(sheet)).toBeUndefined()
    arrive(new Response(JSON.stringify({ org: 'acme', people: [], teams: [], kpis: [{ id: 'k-1', label: 'Sign-ups' }] }), { headers: { 'content-type': 'application/json' } }))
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
