import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClientProvider } from '@tanstack/react-query'
import { createQueryClient } from '@/api/queryClient'
import { TEAM_KEY } from '@/api/queries'
import { I18nProvider } from '@/i18n'
import type { Locale } from '@/i18n/locale'
import type { ReplicaSource } from './replicaNotice'
import { TeamsUnread } from './TeamsUnread'
import type { TroubledTeam } from './useTeamsUnread'
import { WorkUnread } from './WorkUnread'

const TRIED = '2026-12-06T09:00:00Z'
const READ = '2026-12-06T08:00:00Z'
/** A code a newer node may give: it is not on the list this client was built with. */
const NEWER = 'sinceThen' as unknown as 'unknown'

const place = (team: string, label: string) => ({ org: 'acme', team, label })
const failed = (team: string, label: string, error = new Error('down')): TroubledTeam => ({ ...place(team, label), error })
const copy = (team: string, label: string, source: Partial<ReplicaSource> = {}): TroubledTeam => ({ ...place(team, label), source: { kind: 'replica', fetchedAt: READ, triedAt: TRIED, errorCode: 'couldNotReach', ...source } })

function show(teams: readonly TroubledTeam[], { about = 'requests', locale = 'en' }: { about?: 'requests' | 'work'; locale?: Locale } = {}) {
  const client = createQueryClient([0, 0])
  render(
    <QueryClientProvider client={client}>
      <I18nProvider initial={locale}>
        {about === 'work' ? <WorkUnread teams={teams} /> : <TeamsUnread teams={teams} />}
      </I18nProvider>
    </QueryClientProvider>,
  )
  return client
}

/** What stands behind the mark. */
const behind = () => document.querySelector('[data-slot="info-content"]')?.textContent ?? ''
const requestNotice = () => waitFor(() => {
  const notice = screen.getByRole('alert')
  expect(notice).toHaveClass('framed-notice')
  return notice
})
const reason = async () => (await requestNotice()).querySelector('.framed-notice-reason') as HTMLElement

describe('the one line about the teams that could not be read', () => {
  it('is not there while every team is read', () => {
    show([])
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('names the one team and shows the reason and time in the notice', async () => {
    show([copy('app', 'App')])
    const line = await requestNotice()
    expect(within(line).getByText('The requests of App could not be read')).toBeVisible()
    const reasonWords = await reason()
    expect(reasonWords.textContent).toMatch(/^This node could not get an answer from the team’s node\.What was read at .+ is shown\.$/)
    expect(reasonWords).toBeVisible()
  })

  it('says how many, with each team’s reason and time in one notice', async () => {
    show([copy('app', 'App'), failed('web', 'Web'), copy('docs', 'Docs', { errorCode: 'refused' })])
    const notice = await requestNotice()
    expect(within(notice).getByText('The requests of 3 teams could not be read')).toBeVisible()
    const each = [...notice.querySelectorAll('.teams-unread-team')].map((team) => team.textContent)
    expect(each).toHaveLength(3)
    expect(each[0]).toMatch(/^AppThis node could not get an answer .+ is shown\.$/)
    // Nothing was read of a team that failed, so no time is said of it.
    expect(each[1]).toBe('WebThe node cannot be reached. Try again in a moment.')
    expect(each[2]).toMatch(/^DocsThe team’s node answered with an error\.What was read at .+ is shown\.$/)
  })

  it('reads every team in it again from its one button', async () => {
    const client = show([failed('web', 'Web'), copy('app', 'App')])
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    await userEvent.setup().click(within(await requestNotice()).getByRole('button', { name: 'Read again' }))
    expect(invalidate.mock.calls.map(([filter]) => filter?.queryKey)).toEqual([[...TEAM_KEY, 'acme', 'web'], [...TEAM_KEY, 'acme', 'app']])
  })

  it('says of the work of a team that failed that it is not here, once, and not of a copy', () => {
    show([failed('app', 'App'), failed('web', 'Web')], { about: 'work' })
    expect(screen.getByRole('status').querySelector('[data-slot="info"]')?.textContent).toBe('2 teams could not be read')
    expect(behind().match(/The blocked work of a team that could not be read is not here\./g)).toHaveLength(1)
  })

  it('has nothing to say of missing work when every team is shown as a copy', () => {
    show([copy('app', 'App')], { about: 'work' })
    expect(screen.getByRole('status').querySelector('[data-slot="info"]')?.textContent).toBe('App could not be read')
    expect(behind()).not.toContain('is not here')
  })

  it('says a copy that has not been read at all has not been', async () => {
    show([copy('app', 'App', { fetchedAt: undefined })])
    expect((await reason()).textContent).toBe('This node could not get an answer from the team’s node.It has not been read yet.')
  })

  it('says the sentence the team’s node gave, as plain text cut at 200 characters, when it gave no code', async () => {
    show([copy('app', 'App', { errorCode: undefined, error: `<a href="https://example.test">${'because '.repeat(60)}end</a>` })])
    const card = await reason()
    expect(card.textContent).toContain('Its node could not be reached: <a href="https://example.test">because')
    expect(card.textContent).toContain('…')
    expect(card.querySelector('a')).toBeNull()
  })

  it.each([
    ['unknown', 'unknown' as const],
    ['one this client does not know', NEWER],
  ])('draws the node’s sentence when the code is %s', async (_name, errorCode) => {
    show([copy('app', 'App', { errorCode, error: 'the node’s sentence' })])
    expect(await reason()).toHaveTextContent('Its node could not be reached: the node’s sentence')
  })

  it('draws nothing the node wrote when it gave a code, and says so when there is neither', async () => {
    show([copy('app', 'App', { error: 'the node wrote this' }), copy('web', 'Web', { errorCode: 'unknown' })])
    const card = await reason()
    expect(card).not.toHaveTextContent('the node wrote this')
    expect(card).toHaveTextContent('The reason is not known.')
  })

  it('says it in Japanese', async () => {
    show([copy('app', 'App'), failed('web', 'Web')], { locale: 'ja' })
    const line = await requestNotice()
    expect(within(line).getByText('2 チームのリクエストを読み込めませんでした')).toBeVisible()
    const card = await reason()
    expect(card).toHaveTextContent('に読んだ内容を表示しています。')
    expect(card).not.toHaveTextContent('写し')
    expect(within(line).getByRole('button', { name: 'もう一度読み込む' })).toBeInTheDocument()
  })
})
