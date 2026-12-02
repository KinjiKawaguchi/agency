import { screen, waitFor, within } from '@testing-library/react'
import { sampleTeamView, type Explanation, type TeamView } from '../../../api/teamview'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

const PROPOSAL = 'Add a second frontend agent'
const withExplanation = (explanation: Explanation): TeamView => ({ ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? { ...request, explanation } : request)) })
const explanationOf = (parts: unknown[], summary = 'Decide whether a second agent joins.'): Explanation => ({ summary, background: { about: 'It is about the second agent.', whyNow: 'The release is near.', ifNobodyDecides: 'The release moves.', terms: [{ term: 'forecast', meaning: 'The date the board says it is done.' }] }, parts: parts as Explanation['parts'] })

async function openProposal(options: Parameters<typeof createTestNode>[0] = {}) {
  renderApp({ node: createTestNode(options), path: '/desk' })
  await screen.findByRole('heading', { level: 2, name: PROPOSAL })
  const first = document.querySelector('.inbox-post.is-first') as HTMLElement
  // The explanation is loaded when the request is opened: what is first drawn is `context`.
  if (options.richRequests === true) await waitFor(() => expect(first.querySelector('.inbox-explanation')).not.toBeNull())
  return first
}

describe('the first post of a request, on a node that lists `richRequests`', () => {
  it('draws the summary, the background with its headings in the viewer’s words, and every part', async () => {
    const first = await openProposal({ richRequests: true })
    const inside = within(first)
    expect(await inside.findByText('Decide whether a second frontend agent works on the web client for two weeks.')).toBeVisible()
    for (const heading of ['Background', 'What it is about', 'Why now', 'If nobody decides', 'Words']) expect(inside.getAllByText(heading).length).toBeGreaterThan(0)
    expect(inside.getByText('forecast')).toBeVisible()
    // The numbers of a change, a table, bars written from their integers, a checklist, a caution of the author and a source.
    expect(inside.getAllByText('Epic done').length).toBeGreaterThan(0)
    expect(inside.getByRole('table')).toHaveTextContent('Weekly usage')
    expect(inside.getByText('61.2%')).toBeVisible()
    expect(inside.getByText('70.1%')).toBeVisible()
    expect(inside.getByText('A branch for the agent')).toBeVisible()
    expect(inside.getByText('(done)')).toBeVisible()
    expect(inside.getByText('(to do)')).toBeVisible()
    expect(inside.getByText('Lead’s caution')).toBeVisible()
    expect(inside.getByText(/The usage limit is shared with the other teams/)).toBeVisible()
    expect(inside.getByText('Source')).toBeVisible()
  })

  it('names the recommended column of a table as the author’s claim, and the controls recommend only the option that is marked', async () => {
    const first = await openProposal({ richRequests: true })
    const table = within(first).getByRole('table')
    expect(within(table).getAllByText('The author’s pick')).toHaveLength(1)
    // The sample's table recommends the first option column; the option marked as recommended is the one the controls name.
    const group = screen.getByRole('radiogroup', { name: 'Options' })
    expect(within(group).getAllByText(/recommend/i)).toHaveLength(1)
  })

  it('makes no link, button or control of what the author wrote', async () => {
    const text = 'See https://example.test/a, write to a@example.test or call 03-1234-5678 on 2026-12-01.'
    const view = withExplanation(explanationOf([{ type: 'text', text }, { type: 'source', text }, { type: 'caution', text }]))
    const first = await openProposal({ richRequests: true, view })
    expect(within(first).getAllByText(/See https:\/\/example.test\/a/)).toHaveLength(3)
    expect(first.querySelectorAll('.inbox-explanation a, .inbox-explanation button, .inbox-explanation input, .inbox-explanation [role="button"]')).toHaveLength(0)
  })

  it('draws a mock under a heading that says whose it is, the author of the first post, and names its frame by the same words', async () => {
    const view = withExplanation(explanationOf([{ type: 'mock', title: 'The list screen', html: '<p>Two rows</p>', fallback: 'A list of two rows.' }]))
    const first = await openProposal({ richRequests: true, view })
    const heading = within(first).getByText('Lead’s mock')
    expect(heading).toHaveClass('inbox-exp-title')
    expect(within(first).getByTitle('Lead’s mock').tagName).toBe('IFRAME')
    // The words of the mock are not the page's to show beside it: its own title is in the frame and in the words that stand in its place.
    expect(within(first).queryByText('The list screen')).toBeNull()
  })

  it('leaves out an unknown part, an empty text with its heading, and fills a bar that is over its `max`', async () => {
    const view = withExplanation(explanationOf([{ type: 'hologram', title: 'From a later release' }, { type: 'text', title: 'Heading of nothing', text: '' }, { type: 'bars', title: 'Over', items: [{ label: 'Big', value: 3000 }], max: 1000 }]))
    const first = await openProposal({ richRequests: true, view })
    expect(within(first).queryByText('From a later release')).toBeNull()
    expect(within(first).queryByText('Heading of nothing')).toBeNull()
    expect(first.querySelector('.inbox-exp-track i')).toHaveStyle({ width: '100%' })
  })

  it('draws no explanation heading for an explanation whose background is empty', async () => {
    const view = withExplanation({ summary: 'Only a summary.', background: { about: '', whyNow: '', ifNobodyDecides: '' }, parts: [] })
    const first = await openProposal({ richRequests: true, view })
    expect(within(first).getByText('Only a summary.')).toBeVisible()
    expect(within(first).queryByText('Background')).toBeNull()
    expect(within(first).queryByText('Why now')).toBeNull()
  })
})

describe('the first post of a request, on a node that does not list `richRequests`', () => {
  it('draws `context` and nothing of an explanation', async () => {
    const view = withExplanation(explanationOf([{ type: 'text', text: 'A part.' }]))
    const first = await openProposal({ view })
    expect(within(first).getByText('The web client epic is behind its forecast by four days.')).toBeVisible()
    expect(within(first).queryByText('Why now')).toBeNull()
    expect(within(first).queryByText('A part.')).toBeNull()
  })
})
