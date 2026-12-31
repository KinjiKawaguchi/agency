import userEvent from '@testing-library/user-event'
import { openComments, openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const WORDS = 'Words reach the team’s agents, so the team takes them only from a browser or app it lets write to its agents. A choice alone is taken from any of yours.'

describe('the answer box says who takes an answer in words', () => {
  it('says nothing while only an option is chosen, and says it once words are written', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    const box = await openDecide()
    await user.click(box.getByRole('checkbox', { name: /Approve/ }))
    expect(box.queryByText(WORDS)).not.toBeInTheDocument()

    const field = box.getByRole('textbox')
    await user.type(field, 'Ship it on Friday')
    expect(box.getByText(WORDS).closest('[data-slot="info-content"]')).toBeNull()

    await user.clear(field)
    expect(box.queryByText(WORDS)).not.toBeInTheDocument()
  })
})

describe('the comments say who takes a comment', () => {
  it('says nothing while nothing is written, and says it once words are', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    const comments = await openComments()
    expect(comments.queryByText(WORDS)).not.toBeInTheDocument()

    const field = comments.getByRole('textbox')
    await user.type(field, 'Ship it on Friday')
    expect(comments.getByText(WORDS).closest('[data-slot="info-content"]')).toBeNull()

    await user.clear(field)
    expect(comments.queryByText(WORDS)).not.toBeInTheDocument()
  })
})
