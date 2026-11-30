import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView, type Explanation, type TeamRequest } from '../../../api/teamview'
import { I18nProvider } from '../../../i18n'
import { FirstPostBody } from './FirstPostBody'

// The check of the capability is a query of the node; the replaced explanation is a matter of what the component is given, so it is tried with the capability given.
vi.mock('./useRichRequests', () => ({ useRichRequests: () => true }))

const proposal = (): TeamRequest => sampleTeamView.requests.find((request) => request.title === 'Add a second frontend agent') as TeamRequest
const explanationOf = (text: string): Explanation => ({ summary: 'Decide.', background: { about: 'About.', whyNow: '', ifNobodyDecides: '' }, parts: [{ type: 'source', text }] })
const shown = (explanation: Explanation) => (
  <I18nProvider initial="en">
    <FirstPostBody request={{ ...proposal(), explanation }} author="lead" />
  </I18nProvider>
)

describe('an explanation replaced while the request is open', () => {
  it('says that it changed, draws the new one, and stops saying so once the change is read', async () => {
    const view = render(shown(explanationOf('First source.')))
    await screen.findByText(/First source\./)
    expect(screen.queryByRole('status')).toBeNull()
    view.rerender(shown(explanationOf('Second source.')))
    expect(screen.getByRole('status')).toHaveTextContent('The explanation was rewritten. Read it again before you decide.')
    expect(screen.getByText(/Second source\./)).toBeVisible()
    await act(async () => userEvent.click(screen.getByRole('button', { name: 'I have read it' })))
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('does not say it for a request that is given again with the same explanation', async () => {
    const same = explanationOf('Same.')
    const view = render(shown(same))
    await screen.findByText(/Same\./)
    view.rerender(shown(structuredClone(same)))
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('says it again when what was read is replaced once more', async () => {
    const view = render(shown(explanationOf('One.')))
    await screen.findByText(/One\./)
    view.rerender(shown(explanationOf('Two.')))
    await act(async () => userEvent.click(screen.getByRole('button', { name: 'I have read it' })))
    view.rerender(shown(explanationOf('Three.')))
    expect(screen.getByRole('status')).toBeVisible()
  })
})
