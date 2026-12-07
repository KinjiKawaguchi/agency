import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { teamEvaluation } from '../mock/evaluation'
import { createMockNode } from '../mock/node'
import { formatDuration } from './duration'
import { renderApp } from '../test/render'

const section = async (name: string) => within((await screen.findByRole('heading', { level: 2, name })).closest('section') as HTMLElement)

describe('evaluation', () => {
  it('shows each team’s headline numbers, new features first', async () => {
    renderApp({ path: '/evaluation', evaluation: true })
    const app = await section('App team')
    const labels = Array.from(document.querySelectorAll('.ev-team')[0]?.querySelectorAll('.ev-tile-label') ?? []).map((label) => label.textContent)
    expect(labels).toEqual(['New features merged', 'New features: lead time, pull request', 'New features: lead time, issue', 'Pull requests merged', 'Lead time, pull request', 'Lead time, issue', 'Main was red', 'Reverts', 'Cost per merged pull request'])
    expect(app.getByText('New features merged').parentElement?.querySelector('.ev-tile-value')?.textContent).toMatch(/^\d+$/)
    expect(screen.getByRole('heading', { level: 2, name: 'Site team' })).toBeInTheDocument()
  })

  /** The value and the note of the tile with this label, in the first team's numbers. */
  const tile = (label: string): { value: string | null | undefined; note: string | null | undefined } => {
    const found = Array.from(document.querySelectorAll('.ev-team')[0]?.querySelectorAll('.ev-tile') ?? []).find((one) => one.querySelector('.ev-tile-label')?.textContent === label)
    return { value: found?.querySelector('.ev-tile-value')?.textContent, note: found?.querySelector('.ev-tile-note')?.textContent }
  }

  it('shows the lead times of new features alone, as the node gives them, beside those of every pull request', async () => {
    const now = new Date('2026-11-19T12:00:00Z')
    renderApp({ path: '/evaluation', node: createMockNode({ evaluation: true, now }) })
    await section('App team')
    const numbers = teamEvaluation('app', 14, now).summary
    const duration = (seconds: number | undefined): string => formatDuration(seconds ?? Number.NaN, { minute: 'm', hour: 'h', day: 'd' })
    const feature = numbers.newFeature
    expect(feature?.prLeadMedianSeconds).toBeDefined()
    expect(tile('New features: lead time, pull request')).toEqual({ value: duration(feature?.prLeadMedianSeconds), note: `Median. 9 in 10 take under ${duration(feature?.prLeadP90Seconds)}.` })
    expect(tile('New features: lead time, issue')).toEqual({ value: duration(feature?.issueLeadMedianSeconds), note: `Median. 9 in 10 take under ${duration(feature?.issueLeadP90Seconds)}.` })
    // Beside them, the lead times of every pull request, which are other numbers.
    expect(tile('Lead time, pull request').value).toBe(duration(numbers.prLeadMedianSeconds))
    expect(tile('Lead time, pull request').value).not.toBe(tile('New features: lead time, pull request').value)
  })

  it('says there is none, not 0, when the node leaves the new features out of a period in which none merged', async () => {
    const node = createMockNode({ evaluation: true })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (!new URL(request.url).pathname.endsWith('/evaluation')) return answer
      const body = (await answer.json()) as { teams: Array<{ summary: Record<string, unknown> }> }
      for (const team of body.teams) delete team.summary.newFeature
      return new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/evaluation', node, client })
    await section('App team')
    for (const label of ['New features: lead time, pull request', 'New features: lead time, issue']) expect(tile(label), label).toEqual({ value: '—', note: 'None in this period' })
    expect(tile('Lead time, pull request').value).toMatch(/\d/)
  })

  /** A node whose evaluation answer has the pull requests without a team: two in `acme/app` for the org, and the first team listing them. */
  const withPullRequestsWithoutTeam = () => {
    const node = createMockNode({ evaluation: true })
    const counts = (feat: number, fix: number) => ({ feat, fix, refactor: 0, docs: 0, test: 0, chore: 0, other: 0 })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (!new URL(request.url).pathname.endsWith('/evaluation')) return answer
      const body = (await answer.json()) as { teams: Array<Record<string, unknown>>; withoutTeam?: unknown }
      const repository = { repo: 'acme/app', merged: counts(1, 2), reverts: 1 }
      const first = body.teams[0]
      if (first !== undefined) first.withoutTeam = [repository]
      body.withoutTeam = { merged: counts(1, 2), reverts: 1, byRepository: [repository] }
      return new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } })
    })
    return { node, client }
  }

  it('draws the org’s pull requests without a team after the teams, by repository and type, with the total', async () => {
    const { node, client } = withPullRequestsWithoutTeam()
    renderApp({ path: '/evaluation', node, client })
    const without = within(await screen.findByRole('region', { name: 'Pull requests without a team' }))
    const rows = without.getAllByRole('row').map((row) => Array.from(row.querySelectorAll('th, td')).map((cell) => cell.textContent))
    expect(rows).toEqual([
      ['Repository', 'Merged', 'By type', 'Reverts'],
      ['acme/app', '3', 'New feature 1 · Fix 2', '1'],
      ['All repositories', '3', 'New feature 1 · Fix 2', '1'],
    ])
    expect(without.getByText(/Set the team field when you file an issue/)).toBeInTheDocument()
    const sections = Array.from(document.querySelectorAll('section.ev-team h2')).map((heading) => heading.textContent)
    expect(sections.indexOf('Pull requests without a team')).toBeGreaterThan(sections.indexOf('App team'))
  })

  it('says under a team that lists some how many merged in its repositories with no team, and nothing under the others', async () => {
    const { node, client } = withPullRequestsWithoutTeam()
    renderApp({ path: '/evaluation', node, client })
    const app = await section('App team')
    expect(app.getByText(/^4 more merged in this team’s repositories with no team/)).toBeInTheDocument()
    const site = await section('Site team')
    expect(site.queryByText(/with no team/)).not.toBeInTheDocument()
  })

  it('draws nothing of them when the node leaves them out: no team names a board field', async () => {
    renderApp({ path: '/evaluation', evaluation: true })
    await section('App team')
    expect(screen.queryByRole('region', { name: 'Pull requests without a team' })).not.toBeInTheDocument()
    expect(screen.queryByText(/with no team/)).not.toBeInTheDocument()
  })

  it('names them in Japanese with the glossary’s word', async () => {
    const { node, client } = withPullRequestsWithoutTeam()
    renderApp({ path: '/evaluation', node, client, locale: 'ja' })
    const without = within(await screen.findByRole('region', { name: 'チームのないプルリクエスト' }))
    expect(without.getByText('すべてのリポジトリ')).toBeInTheDocument()
    expect(screen.getByText(/ほかにチームのないマージが 4 件あります/)).toBeInTheDocument()
  })

  it('says an org the viewer does not have is not shown, and which one is, and says nothing for one the viewer has or none asked for', async () => {
    renderApp({ path: '/evaluation?org=nowhere', evaluation: true })
    expect(await screen.findByText('You do not have the org “nowhere”. Showing Acme.')).toBeInTheDocument()
    await section('App team')
    cleanup()
    renderApp({ path: '/evaluation?org=acme', evaluation: true })
    await section('App team')
    expect(screen.queryByText(/You do not have the org/)).not.toBeInTheDocument()
    cleanup()
    renderApp({ path: '/evaluation', evaluation: true })
    await section('App team')
    expect(screen.queryByText(/You do not have the org/)).not.toBeInTheDocument()
  })

  it('says it in Japanese, and names what was asked for as the node would print it', async () => {
    renderApp({ path: '/evaluation?org=no%E2%80%AEwhere', evaluation: true, locale: 'ja' })
    expect(await screen.findByText('組織「no?where」はありません。Acme を表示しています。')).toBeInTheDocument()
  })

  it('reads in Japanese', async () => {
    renderApp({ path: '/evaluation', evaluation: true, locale: 'ja' })
    await screen.findByRole('heading', { level: 2, name: /App/ })
    expect(tile('新機能のリードタイム (プルリクエスト)').value).toMatch(/\d/)
    expect(tile('新機能のリードタイム (issue)').value).toMatch(/\d/)
  })

  // The age is read against the clock of the page, so the node says what time it is by that clock too.
  const nodeOfNow = () => createMockNode({ evaluation: true, now: new Date() })

  it('says how old a team’s numbers are, from when the node read GitHub, and says nothing for a team whose node does not say', async () => {
    renderApp({ path: '/evaluation', node: nodeOfNow() })
    const app = await section('App team')
    expect(app.getByText('Numbers read 12 minutes ago')).toBeInTheDocument()
    const site = await section('Site team')
    expect(site.queryByText(/Numbers read/)).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    renderApp({ path: '/evaluation', node: nodeOfNow(), locale: 'ja' })
    expect(await screen.findByText('12 分前の数字')).toBeInTheDocument()
  })

  it('shows a team the node is still reading as being read, not as failed, and asks again by itself until its numbers are in', async () => {
    const node = createMockNode({ evaluation: true, evaluationUnavailableTeam: 'site', evaluationStillReading: 2 })
    const asked: string[] = []
    const client = createApiClient((request) => {
      if (new URL(request.url).pathname.endsWith('/evaluation')) asked.push(request.url)
      return node.handle(request)
    })
    renderApp({ path: '/evaluation', node, client, evaluationReadingMs: 30 })
    const reading = await screen.findByText('The numbers are being read from GitHub. This page asks again by itself.')
    expect(reading).toHaveAttribute('role', 'status')
    expect(screen.queryByText(/could not report its numbers/)).not.toBeInTheDocument()
    // The node answers with the team on its third answer; the screen got there by asking, with nothing pressed.
    expect(await screen.findByRole('heading', { level: 2, name: 'Site team' }, { timeout: 5000 })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByText('The numbers are being read from GitHub. This page asks again by itself.')).not.toBeInTheDocument())
    expect(asked).toHaveLength(3)
  })

  it('does not ask again for a team that failed for another reason, and says why', async () => {
    const node = createMockNode({ evaluation: true, evaluationUnavailableTeam: 'site' })
    let asked = 0
    const client = createApiClient((request) => {
      if (new URL(request.url).pathname.endsWith('/evaluation')) asked += 1
      return node.handle(request)
    })
    renderApp({ path: '/evaluation', node, client, evaluationReadingMs: 20 })
    expect(await screen.findByText('This team could not report its numbers: Its node did not answer.')).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 150))
    expect(asked).toBe(1)
  })

  it('draws merged pull requests per day, one column for each day, and names every type', async () => {
    renderApp({ path: '/evaluation', evaluation: true })
    const app = await section('App team')
    expect(app.getByRole('group', { name: 'Merged pull requests per day' }).querySelectorAll('.ev-col')).toHaveLength(14)
    const legend = app.getAllByRole('list')[0] as HTMLElement
    expect(within(legend).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['New feature', 'Fix', 'Refactor', 'Docs', 'Test', 'Chore', 'Other', 'Revert'])
  })

  it('draws the lead time and the cost per merged pull request as lines over the same days', async () => {
    renderApp({ path: '/evaluation', evaluation: true })
    const app = await section('App team')
    const lead = app.getByRole('group', { name: 'Lead time' })
    expect(lead.querySelectorAll('path.ev-line')).toHaveLength(2)
    expect(lead.querySelectorAll('.ev-cell')).toHaveLength(14)
    expect(app.getByRole('group', { name: 'Cost per merged pull request' }).querySelectorAll('path.ev-line')).toHaveLength(1)
  })

  it('redraws every chart for a longer period and keeps it in the address', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/evaluation', evaluation: true })
    await section('App team')
    await user.click(screen.getByRole('button', { name: '30 days' }))
    await waitFor(() => expect(screen.getAllByRole('group', { name: 'Reverts per day' })[0]?.querySelectorAll('.ev-col')).toHaveLength(30))
    expect(screen.getByRole('button', { name: '30 days' })).toHaveAttribute('aria-pressed', 'true')
  })

  it('gives the same days in a table for anyone who cannot read the colors', async () => {
    renderApp({ path: '/evaluation', evaluation: true })
    const app = await section('App team')
    const table = within(app.getByRole('table', { hidden: true }))
    expect(table.getAllByRole('rowheader', { hidden: true })).toHaveLength(14)
  })

  it('names the route an agent reads, with the period', async () => {
    renderApp({ path: '/evaluation?days=30', evaluation: true })
    expect(await screen.findByText('The same numbers, for an agent to cite: GET /api/orgs/acme/evaluation?days=30')).toBeInTheDocument()
  })

  it('says so when the node does not report evaluation numbers', async () => {
    renderApp({ path: '/evaluation' })
    expect(await screen.findByText('This node does not report evaluation numbers yet.')).toBeInTheDocument()
  })

  it('says so, in the place of the numbers, when the node could not read them', async () => {
    renderApp({ path: '/evaluation', evaluation: true, evaluationFailsWith: 503 })
    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(2))
    const texts = screen.getAllByRole('alert').map((alert) => alert.textContent)
    expect(texts).toContain('A team could not report its numbers right now: The node could not answer just now. Try again in a moment.')
    expect(texts).toContain('A team could not report its effort right now: The node could not answer just now. Try again in a moment.')
    expect(texts.join(' ')).not.toContain('The evaluation could not be read')
    expect(screen.getByRole('heading', { level: 1, name: 'Evaluation' })).toBeInTheDocument()
  })

  it('draws the teams that answered and says why one could not, instead of blanking the screen', async () => {
    renderApp({ path: '/evaluation', evaluation: true, evaluationUnavailableTeam: 'site' })
    const app = await section('App team')
    expect(app.getByRole('group', { name: 'Merged pull requests per day' })).toBeInTheDocument()
    const speed = (await screen.findAllByRole('heading', { level: 2, name: 'Site team' }))[0] as HTMLElement
    expect(within(speed.closest('section') as HTMLElement).getByText('This team could not report its numbers: Its node did not answer.')).toBeInTheDocument()
    const effort = (await screen.findAllByRole('heading', { level: 3, name: 'Site team' }))[0] as HTMLElement
    expect(within(effort.closest('section') as HTMLElement).getByText('This team could not report its numbers: Its node did not answer.')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('lets the viewer pick an org when they belong to several', async () => {
    renderApp({ path: '/evaluation', evaluation: true, moreOrgs: true })
    const select = await screen.findByRole('combobox', { name: 'Org' })
    expect(within(select).getAllByRole('option').length).toBeGreaterThan(1)
  })

  it('reads in Japanese with the glossary’s words', async () => {
    renderApp({ path: '/evaluation', evaluation: true, locale: 'ja' })
    expect(await screen.findByRole('heading', { level: 2, name: 'Appチーム' })).toBeInTheDocument()
    expect(screen.getAllByText('マージしたプルリクエスト').length).toBeGreaterThan(0)
  })
})

// The effort of the days is made up from the dates of the days (a weekend costs less), so it is the same only for the same days, and the
// week of the budget starts on a Monday: a node whose clock is not pinned says a different thing each week. The days of this node are the
// week of 13 to 19 November 2026, and its budget is the week from Monday 16 November.
const pinnedNode = (options: { budget?: true } = {}) => createMockNode({ evaluation: true, now: new Date('2026-11-19T12:00:00Z'), ...options })

describe('evaluation: where effort goes', () => {
  const effortOf = async (team: string) => {
    const heading = (await screen.findAllByRole('heading', { level: 3, name: `${team} team` }))[0] as HTMLElement
    return within(heading.closest('section') as HTMLElement)
  }

  it('shows each work type of a team with its share, and the plan beside it', async () => {
    renderApp({ path: '/evaluation', node: pinnedNode() })
    const app = await effortOf('App')
    const rows = app.getAllByRole('listitem').filter((item) => item.classList.contains('ev-alloc-row'))
    expect(rows.map((row) => row.querySelector('.ev-alloc-name')?.textContent)).toEqual(['New feature', 'Improvement', 'Maintenance', 'Tech debt', 'Incident', 'Unclassified'])
    expect(rows[0]?.textContent).toMatch(/intended 50%/)
    expect(rows[5]?.textContent).not.toMatch(/intended/)
    expect(rows[0]?.querySelector('.ev-alloc-mark')).not.toBeNull()
    expect(rows[5]?.querySelector('.ev-alloc-mark')).toBeNull()
  })

  it('does not ask a node that does not list the effort capability, and says it does not report effort yet', async () => {
    const node = createMockNode({ evaluation: true, effort: false, now: new Date('2026-11-19T12:00:00Z') })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url).pathname)
      return node.handle(request)
    })
    renderApp({ path: '/evaluation', node, client })
    expect(await screen.findByText('This node does not report effort by work type yet.')).toBeInTheDocument()
    expect(asked.some((path) => path.endsWith('/effort'))).toBe(false)
    expect(screen.queryByRole('heading', { level: 3, name: 'App team' })).toBeNull()
  })

  it('asks a node that lists the effort capability, and shows what it answers', async () => {
    const node = pinnedNode()
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url).pathname)
      return node.handle(request)
    })
    renderApp({ path: '/evaluation', node, client })
    expect(await effortOf('App')).toBeDefined()
    expect(asked.some((path) => path.endsWith('/effort'))).toBe(true)
  })

  it('says a failure of the capability read in place, and does not make the section up', async () => {
    const node = pinnedNode()
    const client = createApiClient((request) => (new URL(request.url).pathname === '/api/about' ? Promise.resolve(new Response(JSON.stringify({ error: 'The node is busy.' }), { status: 409, headers: { 'content-type': 'application/json' } })) : node.handle(request)))
    renderApp({ path: '/evaluation', node, client })
    expect(await screen.findByText('The node did not give the answer.')).toBeInTheDocument()
    expect(screen.queryByText('This node does not report effort by work type yet.')).toBeNull()
  })

  it('says unclassified work is left unclassified, not guessed', async () => {
    renderApp({ path: '/evaluation', node: pinnedNode() })
    expect(await within((await effortOf('App')).getByText(/stays unclassified/).parentElement as HTMLElement).findByText(/It is not guessed\./)).toBeInTheDocument()
  })

  it('shows the weekly budget as the node computes it, for the week from Monday, and the page computes none', async () => {
    renderApp({ path: '/evaluation', node: pinnedNode({ budget: true }) })
    const app = await effortOf('App')
    expect(await app.findByText('$86 of $100 this week, from Monday 2026-11-16')).toBeInTheDocument()
    expect(app.getByText('Close to the budget')).toBeInTheDocument()
    expect(app.getByRole('img', { name: /spent of a weekly budget of \$100: Close to the budget$/ })).toBeInTheDocument()
    expect(app.getByText('The org is close to its weekly budget: $86 of $100.')).toBeInTheDocument()
  })

  it('says the plan’s weekly budget, and that the node does not report the spend, when the node has no budget capability', async () => {
    renderApp({ path: '/evaluation', node: pinnedNode() })
    const app = await effortOf('App')
    expect(await app.findByText('Weekly budget $100. This node does not report the week’s spend yet.')).toBeInTheDocument()
    expect(app.queryByRole('img', { name: /weekly budget/ })).toBeNull()
  })

  it('says a team has no plan, and compares nothing', async () => {
    renderApp({ path: '/evaluation', node: pinnedNode() })
    const site = await effortOf('Site')
    expect(site.getByText('The org has stated no plan for this team, so there is nothing to compare with.')).toBeInTheDocument()
    expect(site.queryByText(/intended/)).toBeNull()
    expect(site.queryByRole('img', { name: /weekly budget/ })).toBeNull()
  })

  it('draws cost by day for every work type', async () => {
    renderApp({ path: '/evaluation', node: pinnedNode() })
    const app = await effortOf('App')
    expect(app.getByRole('group', { name: 'Cost by day' }).querySelectorAll('.ev-col')).toHaveLength(14)
  })

  it('says so, in the place of the numbers, when the node does not report effort', async () => {
    renderApp({ path: '/evaluation' })
    expect(await screen.findByText('This node does not report effort by work type yet.')).toBeInTheDocument()
  })

  it('names the route an agent reads for the effort', async () => {
    renderApp({ path: '/evaluation?days=30', node: pinnedNode() })
    expect(await screen.findByText(/GET \/api\/orgs\/acme\/effort\?days=30/)).toBeInTheDocument()
  })

  /** A client whose node leaves out `incident` from the effort, and `other` from the merged counts, as an older node might. */
  const clientWithGaps = () => {
    const node = createMockNode({ evaluation: true })
    return createApiClient(async (request) => {
      const reply = await node.handle(request)
      const path = new URL(request.url, 'http://mock.local').pathname
      if (!path.endsWith('/effort') && !path.endsWith('/evaluation')) return reply
      const body = JSON.parse(await reply.text()) as { teams: Array<Record<string, any>> }
      for (const team of body.teams) {
        if (team.byType !== undefined) delete team.byType.incident
        for (const day of team.byDay) {
          if (day.costUsd !== null && typeof day.costUsd === 'object') delete day.costUsd.debt
          if (day.merged !== undefined) delete day.merged.other
        }
        if (team.summary !== undefined) delete team.summary.merged.other
      }
      return new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } })
    })
  }

  it('still draws both sections when the node leaves a type out of a total or of a day', async () => {
    renderApp({ path: '/evaluation', client: clientWithGaps() })
    const app = await effortOf('App')
    expect(app.getAllByRole('listitem').filter((item) => item.classList.contains('ev-alloc-row'))).toHaveLength(6)
    expect(app.getByRole('group', { name: 'Cost by day' }).querySelectorAll('.ev-col')).toHaveLength(14)
    expect(await section('App team')).toBeDefined()
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('has one tab stop for each chart of days, and the arrow keys walk its days', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/evaluation', node: pinnedNode() })
    const app = await section('App team')
    for (const name of ['Merged pull requests per day', 'Lead time', 'Cost per merged pull request', 'Main CI red, per day', 'Reverts per day']) {
      const chart = app.getByRole('group', { name })
      expect(chart.querySelectorAll('.ev-col[tabindex="0"], .ev-cell[tabindex="0"]')).toHaveLength(1)
    }
    const merged = app.getByRole('group', { name: 'Merged pull requests per day' })
    const days = Array.from(merged.querySelectorAll<HTMLElement>('.ev-col'))
    days.at(-1)?.focus()
    await user.keyboard('{ArrowLeft}')
    expect(days.at(-2)).toHaveFocus()
    await user.keyboard('{Home}')
    expect(days[0]).toHaveFocus()
  })

  describe('a team whose runtime reports no token usage', () => {
    const noUsage = () => createMockNode({ evaluation: true, evaluationNoUsageTeam: 'app' })
    const costTile = (team: number): { value: string | null | undefined; note: string | null | undefined } => {
      const found = Array.from(document.querySelectorAll('.ev-team')[team]?.querySelectorAll('.ev-tile') ?? []).find((one) => one.querySelector('.ev-tile-label')?.textContent?.startsWith('Cost'))
      return { value: found?.querySelector('.ev-tile-value')?.textContent, note: found?.querySelector('.ev-tile-note')?.textContent }
    }

    it('says the cost is not known, not 0 and not “none in this period”, while the team that reports usage still has its number', async () => {
      renderApp({ path: '/evaluation', node: noUsage() })
      await section('App team')
      await screen.findByRole('heading', { level: 2, name: 'Site team' })
      expect(costTile(0)).toEqual({ value: '—', note: 'Not known: the team reports no token usage' })
      expect(costTile(1).value).toMatch(/^\$\d/)
      expect(costTile(1).note).toBe('API-priced estimate')
      // The team that reports usage never says it is not known, not even on a day whose window has no pull request.
      expect(within(document.querySelectorAll<HTMLElement>('.ev-team')[1] as HTMLElement).queryByText('Not known: the team reports no token usage')).toBeNull()
    })

    it('says in the day table that the cost of a day is not known, and draws no cost line', async () => {
      const user = userEvent.setup()
      renderApp({ path: '/evaluation', node: noUsage() })
      const app = await section('App team')
      await user.click(app.getAllByText('Show the numbers')[0] as HTMLElement)
      const cells = Array.from(document.querySelectorAll('.ev-team')[0]?.querySelectorAll('tbody tr td:last-child') ?? [])
      expect(cells.length).toBeGreaterThan(0)
      expect(cells.every((cell) => cell.textContent === '—' && cell.querySelector('[title="Not known"]') !== null)).toBe(true)
      // Under the tile, and for each of the 14 days in the place of the cost line's value.
      expect(app.getAllByText('Not known: the team reports no token usage')).toHaveLength(1 + 14)
    })

    it('says it in Japanese', async () => {
      renderApp({ path: '/evaluation', node: noUsage(), locale: 'ja' })
      await screen.findByRole('heading', { level: 2, name: 'Appチーム' })
      const found = Array.from(document.querySelectorAll('.ev-team')[0]?.querySelectorAll('.ev-tile') ?? []).find((one) => one.querySelector('.ev-tile-label')?.textContent === 'マージ 1 件あたりの費用')
      expect(found?.querySelector('.ev-tile-value')?.textContent).toBe('—')
      expect(found?.querySelector('.ev-tile-note')?.textContent).toBe('不明: このチームはトークンの使用量を報告していません')
    })
  })
})
