import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView, type TeamView } from '@/api/teamview'
import { openComments } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// Words chosen in a request's text bring up a button that comments on them: the comment begins with them in quotes, and they lead back to the words.

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'

/** jsdom draws nothing, and its ranges have no place. */
beforeEach(() => {
  Range.prototype.getBoundingClientRect = () => new DOMRect(10, 20, 30, 10)
})
afterEach(() => {
  window.getSelection()?.removeAllRanges()
  Reflect.deleteProperty(Range.prototype, 'getBoundingClientRect')
})

const bodyOf = (): HTMLElement => document.querySelector('.request-body') as HTMLElement

/** Chooses the whole text of the first part of the request's text that has any, as a press and a drag do; gives the words. */
async function choose(): Promise<string> {
  const text = document.createTreeWalker(bodyOf(), NodeFilter.SHOW_TEXT).nextNode() as Text
  const range = document.createRange()
  range.selectNodeContents(text)
  fireEvent.pointerDown(bodyOf())
  window.getSelection()?.removeAllRanges()
  window.getSelection()?.addRange(range)
  fireEvent.pointerUp(bodyOf())
  await act(async () => void (await new Promise((done) => setTimeout(done, 200))))
  return text.data.replace(/\s+/g, ' ').trim()
}
const button = () => document.querySelector<HTMLButtonElement>('.chosen-words')

async function open(title: string, view: TeamView = sampleTeamView) {
  const requests = view.requests.filter((request) => request.title === title)
  renderApp({ node: createTestNode({ view: { ...view, requests } }), path: `/desk?item=acme:app:${requests[0]?.id}`, enrolled: true })
  await screen.findByRole('heading', { level: 2, name: title })
}

describe('words chosen in the text of a request', () => {
  it('begin the comment, over what was written, and take the focus to it', async () => {
    const user = userEvent.setup()
    await open(PROPOSAL)
    const drawer = await openComments(PROPOSAL)
    await user.type(drawer.getByRole('textbox', { name: 'Comment' }), 'Why?')
    const words = await choose()
    expect(button()).toHaveTextContent('Add a comment')
    await user.click(button() as HTMLButtonElement)
    const field = drawer.getByRole('textbox', { name: 'Comment' })
    expect(field).toHaveValue(`“${words}”\nWhy?`)
    expect(field).toHaveFocus()
    expect(button()).toBeNull()
  })

  it('open the comments when they are closed', async () => {
    const user = userEvent.setup()
    await open(PROPOSAL)
    expect(document.querySelector('.page-drawer')).toBeNull()
    const words = await choose()
    await user.click(button() as HTMLButtonElement)
    expect(await screen.findByRole('textbox', { name: 'Comment' })).toHaveValue(`“${words}”\n`)
  })

  it('bring nothing up where no comment can be sent', async () => {
    await open(QUESTION)
    await choose()
    expect(button()).toBeNull()
  })

  it('lead from the comment to the words, and only while the request has them', async () => {
    const user = userEvent.setup()
    const words = String(sampleTeamView.requests.find((request) => request.title === PROPOSAL)?.context).split(/\s+/).slice(0, 3).join(' ')
    const thread = [
      { from: 'lead', text: `“${words}”\nIs it so?`, at: '2026-11-24T12:00:00Z' },
      { from: 'lead', text: '“Not in it at all”\nAnd this?', at: '2026-11-24T12:01:00Z' },
    ]
    await open(PROPOSAL, { ...sampleTeamView, requests: sampleTeamView.requests.map((request) => ({ ...request, thread })) })
    const drawer = await openComments(PROPOSAL)
    const lead = await drawer.findByRole('button', { name: `“${words}”` })
    expect(drawer.getByText('Is it so?')).toBeInTheDocument()
    expect(drawer.getByText(/Not in it at all/)).toHaveTextContent('“Not in it at all” And this?')
    expect(drawer.queryByRole('button', { name: '“Not in it at all”' })).toBeNull()
    const seen = vi.fn()
    Element.prototype.scrollIntoView = seen
    await user.click(lead)
    await waitFor(() => expect(seen).toHaveBeenCalledWith(expect.objectContaining({ block: 'center' })))
    expect(bodyOf().contains(seen.mock.contexts[0] as Node)).toBe(true)
    Reflect.deleteProperty(Element.prototype, 'scrollIntoView')
  })
})
