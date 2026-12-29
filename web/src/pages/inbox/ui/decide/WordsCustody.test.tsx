import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const WORDS = 'Words reach the team’s agents, so the team takes them only from a browser or app it lets write to its agents. A choice alone is taken from any of yours.'

describe('the answer box says who takes an answer in words', () => {
  it('says nothing while only an option is chosen, and says it once words are written', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await user.click(await screen.findByRole('checkbox', { name: /Approve/ }))
    expect(screen.queryByText(WORDS)).not.toBeInTheDocument()

    const [box] = screen.getAllByRole('textbox')
    if (box === undefined) throw new Error('the answer box has no text field')
    await user.type(box, 'Ship it on Friday')
    expect(screen.getByText(WORDS)).toBeInTheDocument()

    await user.clear(box)
    expect(screen.queryByText(WORDS)).not.toBeInTheDocument()
  })
})
