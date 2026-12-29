import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView } from '@/api/teamview'
import { renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

// The line under a request's title says who raised it, in which team, and when. A time that cannot be read is said in the time's own place, as the other lines of the app do (#1936).
const PROPOSAL = 'Add a second frontend agent'
const viewWithTime = (createdAt: string) => ({ ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? { ...request, createdAt } : request)) })
/** The line of the proposal's own page: a request with a time that cannot be read is last in its group, so the proposal is opened from the list. */
const whenOf = async () => {
  await userEvent.setup().click(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }))
  const paper = await screen.findByRole('article')
  await within(paper).findByRole('heading', { level: 2, name: PROPOSAL })
  expect(paper.querySelector('.request-from')).toHaveTextContent(/^Lead$/)
  return paper.querySelector('.request-when') as HTMLElement
}

describe.each([
  { locale: 'en' as const, unknown: 'Time not known' },
  { locale: 'ja' as const, unknown: '時刻は分かりません' },
])('the time of an open request in $locale', ({ locale, unknown }) => {
  it.each(['x', '', '2026-13-45T25:00:00Z'])('says so in the place of the time for a time that cannot be read (%j)', async (createdAt) => {
    renderApp({ view: viewWithTime(createdAt), locale })
    expect((await whenOf()).textContent).toBe(unknown)
  })

  it('says how long ago for a time that reads', async () => {
    renderApp({ view: viewWithTime('2026-11-24T12:00:00Z'), locale })
    const when = (await whenOf()).textContent
    expect(when).not.toBe('')
    expect(when).not.toContain(unknown)
  })
})
