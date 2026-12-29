import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView } from '@/api/teamview'
import { renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

// The line under a request's title says who raised it and when. A time that cannot be read is said as the word alone ("Time not known"), as the other lines of the app do (#1936): the
// line does not carry "From bob" beside it, and a time that reads keeps "From X · time".
const PROPOSAL = 'Add a second frontend agent'
const viewWithTime = (createdAt: string) => ({ ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? { ...request, createdAt } : request)) })
/** The line of the proposal's own page: a request with a time that cannot be read is last in its group, so the proposal is opened from the list. */
const metaLine = async () => {
  await userEvent.setup().click(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }))
  const paper = await screen.findByRole('article')
  await within(paper).findByRole('heading', { level: 2, name: PROPOSAL })
  return paper.querySelector('.inbox-item-meta span') as HTMLElement
}

describe.each([
  { locale: 'en' as const, unknown: 'Time not known', known: /^From Lead · /, noFrom: /From Lead/ },
  { locale: 'ja' as const, unknown: '時刻は分かりません', known: /^Lead から · /, noFrom: /Lead から/ },
])('the time of an open request in $locale', ({ locale, unknown, known, noFrom }) => {
  it.each(['x', '', '2026-13-45T25:00:00Z'])('says the word alone for a time that cannot be read (%j)', async (createdAt) => {
    renderApp({ view: viewWithTime(createdAt), locale })
    const line = await metaLine()
    expect(line.textContent).toBe(unknown)
    expect(line.textContent).not.toMatch(noFrom)
  })

  it('keeps who raised it and when for a time that reads', async () => {
    renderApp({ view: viewWithTime('2026-11-24T12:00:00Z'), locale })
    const line = await metaLine()
    expect(line.textContent).toMatch(known)
    expect(line.textContent).not.toContain(unknown)
  })
})
