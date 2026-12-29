import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView, type Explanation, type TeamView } from '@/api/teamview'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const PROPOSAL = 'Add a second frontend agent'
const withExplanation = (explanation: Explanation): TeamView => ({ ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? { ...request, explanation } : request)) })
const explanationOf = (parts: unknown[], summary = 'Decide whether a second agent joins.'): Explanation => ({ summary, background: { about: 'It is about the second agent.', whyNow: 'The release is near.', ifNobodyDecides: 'The release moves.', terms: [{ term: 'forecast', meaning: 'The date the board says it is done.' }] }, parts: parts as Explanation['parts'] })

async function openProposal(options: Parameters<typeof createTestNode>[0] = {}) {
  renderApp({ node: createTestNode(options), path: PROPOSAL_OPEN })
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
    // Each row starts with its header cell, and the cells of the marked column, and only those, carry the claim.
    const rows = [...table.querySelectorAll('tbody tr')]
    expect(rows.length).toBeGreaterThan(0)
    const marked = [...table.querySelectorAll('thead th')].findIndex((cell) => cell.classList.contains('is-claim'))
    for (const row of rows) {
      const cells = [...row.children]
      expect(cells[0]?.tagName).toBe('TH')
      expect(cells[0]).toHaveAttribute('scope', 'row')
      expect(cells.slice(1).every((cell) => cell.tagName === 'TD')).toBe(true)
      expect(cells.map((cell) => cell.classList.contains('is-claim'))).toEqual(cells.map((_, index) => index === marked && index > 0))
    }
    // The sample's table recommends the first option column; the option marked as recommended is the one the controls name.
    const group = screen.getByRole('group', { name: 'Options' })
    expect(within(group).getAllByText(/recommend/i)).toHaveLength(1)
  })

  it('makes a link of an https address in the author’s text, and none of a `javascript:` or `file:` address or of a Markdown link’s words', async () => {
    const text = 'Read https://example.com/a, not javascript:alert(1) or file:///etc/hosts, and [the report](https://evil.example/x).'
    const view = withExplanation(explanationOf([{ type: 'text', text }]))
    const first = await openProposal({ richRequests: true, view })
    const anchors = [...first.querySelectorAll<HTMLAnchorElement>('.inbox-explanation a')]
    // The https address is a link; a Markdown link is not read, so it stays as written and its own address, host and all, is the link.
    expect(anchors.map((anchor) => [anchor.textContent, anchor.getAttribute('href')])).toEqual([
      ['https://example.com/a', 'https://example.com/a'],
      ['https://evil.example/x', 'https://evil.example/x'],
    ])
    for (const anchor of anchors) {
      expect(anchor).toHaveAttribute('target', '_blank')
      expect(anchor).toHaveAttribute('rel', 'noopener noreferrer')
    }
    expect(within(first).getByText(/javascript:alert\(1\) or file:\/\/\/etc\/hosts, and \[the report\]\(/)).toBeVisible()
    // The words are drawn whole, as written, and stay text to select and copy.
    expect(first.querySelector('.inbox-exp-parts .inbox-post-text')).toHaveTextContent(text)
  })

  it('makes links in every free text of the explanation, titles included, and none in the labels of a change or of bars, a mock, or a control', async () => {
    const at = (where: string): string => `See https://example.com/${where} now.`
    const view = withExplanation({
      summary: at('summary'),
      background: { about: at('about'), whyNow: at('whyNow'), ifNobodyDecides: at('ifNobodyDecides'), terms: [{ term: at('term'), meaning: at('meaning') }] },
      parts: [
        { type: 'text', title: at('title'), text: at('text') },
        { type: 'table', title: at('tableTitle'), columns: [at('column'), 'B'], rows: [[at('rowHead'), at('cell')]] },
        { type: 'checklist', title: at('checklistTitle'), items: [{ text: at('item'), done: false }] },
        { type: 'caution', text: at('caution') },
        { type: 'source', text: at('source') },
        { type: 'delta', title: at('deltaTitle'), rows: [{ label: at('deltaLabel'), from: at('from'), to: at('to') }] },
        { type: 'bars', title: at('barsTitle'), items: [{ label: at('bar'), value: 1 }] },
        { type: 'mock', title: at('mockTitle'), html: `<a href="https://example.com/mock">${at('mock')}</a>`, fallback: at('fallback') },
      ] as Explanation['parts'],
    })
    const first = await openProposal({ richRequests: true, view })
    const linked = [...first.querySelectorAll<HTMLAnchorElement>('.inbox-explanation a')].map((anchor) => anchor.getAttribute('href')?.replace('https://example.com/', ''))
    expect(linked).toEqual([
      'summary', 'about', 'whyNow', 'ifNobodyDecides', 'term', 'meaning', 'title', 'text', 'tableTitle', 'column', 'rowHead', 'cell', 'checklistTitle', 'item', 'caution', 'source',
      'deltaTitle', 'barsTitle',
    ])
    expect(first.querySelectorAll('.inbox-explanation button, .inbox-explanation input, .inbox-explanation [role="button"]')).toHaveLength(0)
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

  it('draws a page in the open request’s main area under a heading that says whose it is, in a frame that names it by the same words, and its words only in the frame’s place', async () => {
    const view = withExplanation({ ...explanationOf([]), page: { html: '<p>Two rows</p>', fallback: 'A list of two rows.' } } as Explanation)
    renderApp({ node: createTestNode({ richRequests: true, view }), path: PROPOSAL_OPEN })
    const frame = await screen.findByTitle('Lead’s page')
    const main = frame.closest('.page-pane') as HTMLElement
    expect(main).not.toBeNull()
    // The band over the page says whose it is, and that it is not the app's screen.
    const band = within(main).getByText('Lead’s page').closest('p')
    expect(band).toHaveClass('inbox-exp-title')
    expect(band).toHaveTextContent('Lead’s pageNot the app’s screen')
    expect(frame.tagName).toBe('IFRAME')
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts')
    expect(screen.queryByText('A list of two rows.')).toBeNull()
    // The rest of the explanation is the first post's, in the thread the header opens; the page is not drawn there again.
    await userEvent.setup().click(screen.getByRole('button', { name: /^Thread/ }))
    const first = await waitFor(() => {
      const post = document.querySelector('.inbox-post.is-first') as HTMLElement | null
      expect(post?.querySelector('.inbox-explanation')).not.toBeNull()
      return post as HTMLElement
    })
    expect(within(first).getAllByText('Background').length).toBeGreaterThan(0)
    expect(first.querySelector('iframe')).toBeNull()
  })

  it('draws the words of a page that has no HTML to draw, with no frame, and a request with only a page is still an explanation', async () => {
    const view = withExplanation({ summary: '', background: { about: '', whyNow: '', ifNobodyDecides: '' }, parts: [], page: { html: '', fallback: 'A list of two rows.' } } as unknown as Explanation)
    renderApp({ node: createTestNode({ richRequests: true, view }), path: PROPOSAL_OPEN })
    expect(await screen.findByText('A list of two rows.')).toBeVisible()
    expect(screen.queryByTitle('Lead’s page')).toBeNull()
  })

  it('leaves out an unknown part, an empty text with its heading, and fills a bar that is over its `max`', async () => {
    const view = withExplanation(explanationOf([{ type: 'hologram', title: 'From a later release' }, { type: 'text', title: 'Heading of nothing', text: '' }, { type: 'bars', title: 'Over', items: [{ label: 'Big', value: 3000 }], max: 1000 }]))
    const first = await openProposal({ richRequests: true, view })
    expect(within(first).queryByText('From a later release')).toBeNull()
    expect(within(first).queryByText('Heading of nothing')).toBeNull()
    expect(first.querySelector('.inbox-exp-track i')).toHaveStyle({ width: '100%' })
  })

  it('draws no summary for an explanation whose summary is empty', async () => {
    const view = withExplanation({ summary: '', background: { about: 'Only a background.', whyNow: '', ifNobodyDecides: '' }, parts: [] })
    const first = await openProposal({ richRequests: true, view })
    expect(within(first).getByText('Only a background.')).toBeVisible()
    expect(first.querySelector('.inbox-exp-summary')).toBeNull()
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
