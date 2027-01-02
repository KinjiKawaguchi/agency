import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClientProvider } from '@tanstack/react-query'
import type { NodeConvergenceEntry } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import { TEAM_KEY } from '@/api/queries'
import { I18nProvider } from '@/i18n'
import type { Locale } from '@/i18n/locale'
import { createMockNode } from '@/mock/node'
import type { ReplicaSource } from '@/shared/replicaNotice'
import { useSaidByPage } from '@/shared/saidByPage'
import type { TroubledTeam } from '@/shared/useTeamsUnread'
import { convergenceWith, late, lateNoTime, manyLate, unreadable } from '@/test/nodesBehind'
import { InboxNotices } from './InboxNotices'

const TRIED = '2026-12-06T09:00:00Z'
const READ = '2026-12-06T08:00:00Z'
/** A code a newer node may give: it is not on the list this client was built with. */
const NEWER = 'sinceThen' as unknown as 'unknown'

const place = (team: string, label: string) => ({ org: 'acme', team, label })
const failed = (team: string, label: string, error = new Error('down')): TroubledTeam => ({ ...place(team, label), error })
const copy = (team: string, label: string, source: Partial<ReplicaSource> = {}): TroubledTeam => ({ ...place(team, label), source: { kind: 'replica', fetchedAt: READ, triedAt: TRIED, errorCode: 'couldNotReach', ...source } })
const many = (count: number) => Array.from({ length: count }, (_, n) => failed(`t${n}`, `Team ${n}`))

interface Shown {
  unsentCount?: number
  unknownCount?: number
  isShort?: boolean
  isSeen?: boolean
  locale?: Locale
  /** The other nodes of the organization, for a viewer who may be told of them. */
  nodes?: readonly NodeConvergenceEntry[]
}

/** What the line at the top of the pane leaves to the page. */
const LeftToPage = () => <span data-testid="left">{useSaidByPage().teams}</span>

function show(teams: readonly TroubledTeam[], { unsentCount = 0, unknownCount = 0, isShort = false, isSeen = true, locale = 'en', nodes }: Shown = {}) {
  const node = createMockNode({ convergence: true })
  const handle = (request: Request) => (request.url.endsWith('/convergence') ? Promise.resolve(Response.json(convergenceWith(nodes ?? []))) : node.handle(request))
  const client = createQueryClient([0, 0])
  const onShowUnsent = vi.fn()
  render(
    <QueryClientProvider client={client}>
      <ApiProvider client={createApiClient(handle)}>
        <I18nProvider initial={locale}>
          <InboxNotices isSeen={isSeen} teams={teams} unsent={{ unsent: unsentCount, unknown: unknownCount }} onShowUnsent={onShowUnsent} isShort={isShort} hasNodes={nodes !== undefined} />
          <LeftToPage />
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  return { client, onShowUnsent }
}

const frame = () => screen.findByRole('status')
/** The words of the frame's lines, without what stands behind them. */
const lines = async () => [...(await frame()).querySelectorAll('.inbox-notice')].map((line) => line.querySelector('[data-slot="info"], .inbox-notice-said')?.textContent)
/** What stands behind the line. */
const behind = async () => (await frame()).querySelector('[data-slot="info-content"]') as HTMLElement
const things = (card: HTMLElement) => within(card).getAllByRole('button', { hidden: true, expanded: false })

describe('what went wrong, over the list of the inbox', () => {
  it('has nothing to say while every team is read and every reply was sent', () => {
    show([])
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('names the one team, with its reason and time behind the line', async () => {
    show([copy('app', 'App')])
    expect(await lines()).toEqual(['The requests of App could not be read'])
    expect((await behind()).textContent).toMatch(/^This node could not get an answer from the team’s node\.What was read at .+ is shown\.$/)
  })

  it.each([3, 40])('says %i teams in one line, and keeps each one and its reason in the list behind it', async (count) => {
    show(many(count))
    expect(await lines()).toEqual([`The requests of ${count} teams could not be read`])
    const rows = things(await behind())
    expect(rows.map((row) => row.textContent)).toEqual(many(count).map(({ label }) => label))
    await userEvent.setup().click(rows[count - 1]!)
    expect(rows[count - 1]).toHaveAttribute('aria-expanded', 'true')
    expect(rows[count - 1]!.closest('li')).toHaveTextContent('The node cannot be reached. Try again in a moment.')
    expect(rows[0]).toHaveAttribute('aria-expanded', 'false')
  })

  it('gives each team its own reason and time', async () => {
    show([copy('app', 'App'), failed('web', 'Web'), copy('docs', 'Docs', { errorCode: 'refused' })])
    await frame()
    const each = things(await behind()).map((row) => row.closest('li')?.textContent)
    expect(each[0]).toMatch(/^AppThis node could not get an answer .+ is shown\.$/)
    // Nothing was read of a team that failed, so no time is said of it.
    expect(each[1]).toBe('WebThe node cannot be reached. Try again in a moment.')
    expect(each[2]).toMatch(/^DocsThe team’s node answered with an error\.What was read at .+ is shown\.$/)
  })

  it('reads every team in it again from its one button', async () => {
    const { client } = show([failed('web', 'Web'), copy('app', 'App')])
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    await userEvent.setup().click(within(await frame()).getAllByRole('button', { name: 'Read again' })[0]!)
    expect(invalidate.mock.calls.map(([filter]) => filter?.queryKey)).toEqual([[...TEAM_KEY, 'acme', 'web'], [...TEAM_KEY, 'acme', 'app']])
  })

  it.each([
    [1, '1 reply could not be sent'],
    [3, '3 replies could not be sent'],
    [40, '40 replies could not be sent'],
  ])('says in one line that %i replies could not be sent, and leads to them', async (unsentCount, said) => {
    const { onShowUnsent } = show([], { unsentCount })
    expect(await lines()).toEqual([said])
    await userEvent.setup().click(within(await frame()).getByRole('button', { name: 'Show' }))
    expect(onShowUnsent).toHaveBeenCalledOnce()
  })

  it.each([
    ['en', 1, 'Not known if 1 reply took effect'],
    ['en', 2, 'Not known if 2 replies took effect'],
    ['ja', 2, '2 件の返信が、反映されたか分かりません'],
  ] as const)('says apart, in %s, of %i replies that it is not known if they took effect, and leads to those', async (locale, unknownCount, said) => {
    const { onShowUnsent } = show([], { unsentCount: 1, unknownCount, locale })
    expect((await lines())[1]).toBe(said)
    const buttons = within(await frame()).getAllByRole('button')
    await userEvent.click(buttons[1] as HTMLElement)
    await userEvent.click(buttons[0] as HTMLElement)
    expect(onShowUnsent.mock.calls).toEqual([['unknown'], ['unsent']])
  })

  it('has one frame for both kinds, the replies first', async () => {
    show(many(40), { unsentCount: 3 })
    expect(await lines()).toEqual(['3 replies could not be sent', 'The requests of 40 teams could not be read'])
    expect(screen.getAllByRole('status')).toHaveLength(1)
  })

  it('has one line for both kinds where there is room for one, and loses nothing behind it', async () => {
    const { client, onShowUnsent } = show(many(3), { unsentCount: 2, isShort: true })
    expect(await lines()).toEqual(['2 kinds of notice'])
    const card = within(await behind())
    expect(card.getByText('2 replies could not be sent')).toBeInTheDocument()
    expect(card.getByText('The requests of 3 teams could not be read')).toBeInTheDocument()
    for (const { label } of many(3)) expect(card.getByText(label)).toBeInTheDocument()
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    const user = userEvent.setup()
    await user.click(card.getByRole('button', { name: 'Show', hidden: true }))
    await user.click(card.getByRole('button', { name: 'Read again', hidden: true }))
    expect(onShowUnsent).toHaveBeenCalledOnce()
    expect(invalidate).toHaveBeenCalledTimes(3)
  })

  it('leaves a kind that is alone its own line where there is room for one', async () => {
    show(many(3), { isShort: true })
    expect(await lines()).toEqual(['The requests of 3 teams could not be read'])
  })

  it.each([
    [true, '1'],
    [false, '0'],
  ])('says it for the whole page only while the list is on the screen: %s', async (isSeen, left) => {
    show(many(3), { isSeen })
    await frame()
    expect(screen.getByTestId('left')).toHaveTextContent(left)
  })

  it('says a copy that has not been read at all has not been', async () => {
    show([copy('app', 'App', { fetchedAt: undefined })])
    expect((await behind()).textContent).toBe('This node could not get an answer from the team’s node.It has not been read yet.')
  })

  it('says the sentence the team’s node gave, as plain text cut at 200 characters, when it gave no code', async () => {
    show([copy('app', 'App', { errorCode: undefined, error: `<a href="https://example.test">${'because '.repeat(60)}end</a>` })])
    const card = await behind()
    expect(card.textContent).toContain('Its node could not be reached: <a href="https://example.test">because')
    expect(card.textContent).toContain('…')
    expect(card.querySelector('a')).toBeNull()
  })

  it.each([
    ['unknown', 'unknown' as const],
    ['one this client does not know', NEWER],
  ])('draws the node’s sentence when the code is %s', async (_name, errorCode) => {
    show([copy('app', 'App', { errorCode, error: 'the node’s sentence' })])
    expect(await behind()).toHaveTextContent('Its node could not be reached: the node’s sentence')
  })

  it('draws nothing the node wrote when it gave a code, and says so when there is neither', async () => {
    show([copy('app', 'App', { error: 'the node wrote this' }), copy('web', 'Web', { errorCode: 'unknown' })])
    const card = await behind()
    expect(card).not.toHaveTextContent('the node wrote this')
    expect(card).toHaveTextContent('The reason is not known.')
  })

  it('says it in Japanese', async () => {
    show([copy('app', 'App'), failed('web', 'Web')], { unsentCount: 2, locale: 'ja' })
    await waitFor(async () => expect(await lines()).toEqual(['2 件の返信を送信できませんでした', '2 チームのリクエストを読み込めませんでした']))
    expect(await behind()).toHaveTextContent('に読んだ内容を表示しています。')
    expect(screen.getAllByRole('button', { name: 'もう一度読み込む' })[0]).toBeVisible()
  })

  it('names the one node that is behind, and says behind the line what it holds and what follows', async () => {
    show([], { nodes: [late(1)] })
    expect(await lines()).toEqual([expect.stringMatching(/^Node 1 has been behind on the organization’s changes since Dec 6, /)])
    expect(await behind()).toHaveTextContent('It has the changes up to #4 of the change history. The newest is #5. Until it catches up, its teams run by the older members and permissions.')
    expect(within(await frame()).queryByRole('button', { name: 'Read again' })).toBeNull()
  })

  it.each([
    ['gives none', lateNoTime(1)],
    ['gives one that is no time', late(1, 'some day')],
  ])('says no time of a node of which the home node %s', async (_what, node) => {
    show([], { nodes: [node] })
    expect(await lines()).toEqual(['Node 1 is behind on the organization’s changes'])
  })

  it('has no place for a time in the row of a node without one', async () => {
    show([], { nodes: [late(1), lateNoTime(2)] })
    await frame()
    expect(things(await behind()).map((row) => row.querySelector('.notice-at')?.textContent)).toEqual([expect.stringContaining('since Dec 6, '), undefined])
  })

  it.each([3, 40])('says %i nodes in one line, and keeps each one behind it', async (count) => {
    show([], { nodes: manyLate(count) })
    expect(await lines()).toEqual([`${count} nodes are behind on the organization’s changes`])
    const card = await behind()
    const rows = things(card)
    expect(rows).toHaveLength(count)
    expect(rows[count - 1]).toHaveTextContent(new RegExp(`^Node ${count}since Dec 6, `))
    await userEvent.setup().click(rows[count - 1]!)
    expect(rows[count - 1]!.closest('li')).toHaveTextContent('It has the changes up to #4 of the change history. The newest is #5.')
    expect(card).toHaveTextContent('Until they catch up, their teams run by the older members and permissions.')
  })

  it('says nothing of a node that could not be read, nor of any while all have caught up', async () => {
    const read = vi.fn()
    const { client } = show([], { nodes: [unreadable] })
    client.getQueryCache().subscribe(({ query }) => void (query.queryKey[0] === 'convergence' && query.state.status === 'success' && read()))
    await waitFor(() => expect(read).toHaveBeenCalled())
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('has two lines for three kinds: the replies, and the others behind the second, each in full', async () => {
    const { client } = show(many(3), { unsentCount: 2, nodes: manyLate(40) })
    await waitFor(async () => expect(await lines()).toEqual(['2 replies could not be sent', '2 more kinds of notice']))
    const card = within(await behind())
    expect(card.getByText('The requests of 3 teams could not be read')).toBeInTheDocument()
    expect(card.getByText('40 nodes are behind on the organization’s changes')).toBeInTheDocument()
    expect(card.getByText('Until they catch up, their teams run by the older members and permissions.')).toBeInTheDocument()
    for (const name of [...many(3).map(({ label }) => label), 'Node 1', 'Node 40']) expect(card.getByText(name)).toBeInTheDocument()
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    await userEvent.setup().click(card.getByRole('button', { name: 'Read again', hidden: true }))
    expect(invalidate).toHaveBeenCalledTimes(3)
  })

  it('has all three behind the one line there is room for', async () => {
    show(many(1), { unsentCount: 1, nodes: [late(1)], isShort: true })
    await waitFor(async () => expect(await lines()).toEqual(['3 kinds of notice']))
    expect(await behind()).toHaveTextContent(/Node 1 has been behind .*Until it catches up, its teams run/)
  })

  it('says the nodes in Japanese', async () => {
    show([], { nodes: manyLate(3), locale: 'ja' })
    await waitFor(async () => expect(await lines()).toEqual(['組織の変更の反映が、3 ノードで遅れています']))
  })
})
