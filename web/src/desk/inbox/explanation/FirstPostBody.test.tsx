import { render, screen } from '@testing-library/react'
import { sampleTeamView, type Explanation, type TeamRequest } from '../../../api/teamview'
import { I18nProvider } from '../../../i18n'
import { FirstPostBody } from './FirstPostBody'

// The check of the capability is a query of the node; what the first post draws of a replaced explanation is a matter of what the component is given, so it is tried with the capability given.
vi.mock('./useRichRequests', () => ({ useRichRequests: () => true }))

const proposal = (): TeamRequest => sampleTeamView.requests.find((request) => request.title === 'Add a second frontend agent') as TeamRequest
const explanationOf = (text: string): Explanation => ({ summary: 'Decide.', background: { about: 'About.', whyNow: '', ifNobodyDecides: '' }, parts: [{ type: 'source', text }] })
const shown = (explanation: Explanation) => (
  <I18nProvider initial="en">
    <FirstPostBody request={{ ...proposal(), explanation }} author="lead" />
  </I18nProvider>
)

describe('the first post of a request whose explanation is replaced while it is open', () => {
  it('draws the explanation as it now is, and leaves telling the change to the open request', async () => {
    const view = render(shown(explanationOf('First source.')))
    await screen.findByText(/First source\./)
    view.rerender(shown(explanationOf('Second source.')))
    expect(screen.getByText(/Second source\./)).toBeVisible()
    expect(screen.queryByText(/First source\./)).toBeNull()
    expect(screen.queryByRole('status')).toBeNull()
  })
})
