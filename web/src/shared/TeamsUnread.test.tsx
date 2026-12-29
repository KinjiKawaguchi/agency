import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClientProvider } from '@tanstack/react-query'
import { createQueryClient } from '@/api/queryClient'
import { TEAM_KEY } from '@/api/queries'
import { I18nProvider } from '@/i18n'
import type { Locale } from '@/i18n/locale'
import type { ReplicaSource } from './replicaNotice'
import { TeamsUnread, type TroubledTeam } from './TeamsUnread'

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
        <TeamsUnread teams={teams} about={about} />
      </I18nProvider>
    </QueryClientProvider>,
  )
  return client
}

/** What stands behind the mark. */
const behind = () => document.querySelector('[data-slot="info-content"]')?.textContent ?? ''

describe('the one line about the teams that could not be read', () => {
  it('is not there while every team is read', () => {
    show([])
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('names the one team, and keeps its reason and the time of what is shown behind the mark', () => {
    show([copy('app', 'App')])
    const line = screen.getByRole('status')
    const mark = screen.getByRole('button', { name: 'The requests of App could not be read' })
    expect(line).toContainElement(mark)
    // The mark stands before the words, in the one button that opens what says why.
    expect(mark.firstElementChild?.tagName.toLowerCase()).toBe('svg')
    expect(mark).toHaveAttribute('aria-controls', document.querySelector('[data-slot="info-content"]')?.id)
    expect(behind()).toMatch(/^This node could not get an answer from the team’s node\.What was read at .+ is shown\.$/)
    expect(document.querySelector('[data-slot="info-content"]')).toHaveAttribute('aria-label', 'About what could not be read')
  })

  it('says how many, with each team behind the mark with its own reason and time', () => {
    show([copy('app', 'App'), failed('web', 'Web'), copy('docs', 'Docs', { errorCode: 'refused' })])
    expect(screen.getAllByRole('status')).toHaveLength(1)
    expect(screen.getByRole('status').querySelector('[data-slot="info"]')?.textContent).toBe('The requests of 3 teams could not be read')
    const each = [...document.querySelectorAll('.teams-unread-team')].map((team) => team.textContent)
    expect(each).toHaveLength(3)
    expect(each[0]).toMatch(/^AppThis node could not get an answer .+ is shown\.$/)
    // Nothing was read of a team that failed, so no time is said of it.
    expect(each[1]).toBe('WebThe node cannot be reached. Try again in a moment.')
    expect(each[2]).toMatch(/^DocsThe team’s node answered with an error\.What was read at .+ is shown\.$/)
  })

  it('reads every team in it again from its one button', async () => {
    const client = show([failed('web', 'Web'), copy('app', 'App')])
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    await userEvent.setup().click(screen.getByRole('button', { name: 'Read again' }))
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

  it('says a copy that has not been read at all has not been', () => {
    show([copy('app', 'App', { fetchedAt: undefined })])
    expect(behind()).toBe('This node could not get an answer from the team’s node.It has not been read yet.')
  })

  it('says the sentence the team’s node gave, as plain text cut at 200 characters, when it gave no code', () => {
    show([copy('app', 'App', { errorCode: undefined, error: `<a href="https://example.test">${'because '.repeat(60)}end</a>` })])
    const card = document.querySelector('[data-slot="info-content"]') as HTMLElement
    expect(card.textContent).toContain('Its node could not be reached: <a href="https://example.test">because')
    expect(card.textContent).toContain('…')
    expect(card.querySelector('a')).toBeNull()
  })

  it.each([
    ['unknown', 'unknown' as const],
    ['one this client does not know', NEWER],
  ])('draws the node’s sentence when the code is %s', (_name, errorCode) => {
    show([copy('app', 'App', { errorCode, error: 'the node’s sentence' })])
    expect(behind()).toContain('Its node could not be reached: the node’s sentence')
  })

  it('draws nothing the node wrote when it gave a code, and says so when there is neither', () => {
    show([copy('app', 'App', { error: 'the node wrote this' }), copy('web', 'Web', { errorCode: 'unknown' })])
    expect(behind()).not.toContain('the node wrote this')
    expect(behind()).toContain('The reason is not known.')
  })

  it('says it in Japanese', () => {
    show([copy('app', 'App'), failed('web', 'Web')], { locale: 'ja' })
    expect(screen.getByRole('status').querySelector('[data-slot="info"]')?.textContent).toBe('2 チームのリクエストを読み込めませんでした')
    expect(behind()).toContain('に読んだ内容を表示しています。')
    expect(behind()).not.toContain('写し')
    expect(screen.getByRole('button', { name: 'もう一度読み込む' })).toBeInTheDocument()
  })
})
