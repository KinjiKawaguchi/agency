import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { progressReport } from '@/mock/progress'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { orgProgress } from '../parts'

const NOW = new Date('2026-12-02T12:00:00Z')
const TOP = '/org/acme/product?tab=goal'
const open = (path: string, options: Parameters<typeof createTestNode>[0] = {}, locale: 'en' | 'ja' = 'en') =>
  renderApp({ path, locale, node: createTestNode({ chart: 'sample', activity: true, progress: true, now: NOW, ...options }), enrolled: true })
const region = () => screen.findByRole('region', { name: locale === 'ja' ? '進み' : 'Progress' })
let locale: 'en' | 'ja' = 'en'

// The section is drawn by its own files from the first draw: until they are here another one stands in its place, which a test would hold on to.
beforeAll(() => orgProgress.load())

describe('the org progress on the goals tab of the top unit', () => {
  beforeEach(() => {
    locale = 'en'
  })

  it('tells the numbers the node gave: merges, reverts, members, the share busy and the cost', async () => {
    open(TOP)
    const progress = progressReport('acme', ['app', 'site'], 7, NOW, undefined)
    const merged = Object.values(progress.merged).reduce((sum, count) => sum + count, 0)
    await region()
    await waitFor(() => expect(within(screen.getByRole('region', { name: 'Progress' })).getByText('Merged').parentElement).toHaveTextContent(String(merged)))
    const section = screen.getByRole('region', { name: 'Progress' })
    expect(within(section).getByText('Reverts').parentElement).toHaveTextContent(String(progress.reverts))
    expect(within(section).getByText('Members who worked').parentElement).toHaveTextContent(`${progress.membersBusy} / ${progress.members.length}`)
    expect(within(section).getByText('Busy').parentElement).toHaveTextContent(`${Math.round((progress.ratios.utilization ?? 0) * 100)}%`)
    expect(within(section).getByText('Cost').parentElement).toHaveTextContent(`$${Math.round(progress.costUsd ?? Number.NaN)}`)
  })

  describe('the cost, when a team reports no token usage', () => {
    const cost = (section: HTMLElement) => within(section).getByText('Cost').parentElement as HTMLElement

    it('says the cost is not known, with no number, when no team reports usage', async () => {
      open(TOP, { progressNoUsageTeams: ['app', 'site'] })
      const section = await region()
      await waitFor(() => expect(cost(section)).toHaveTextContent('Not known: no team reports token usage'))
      expect(cost(section).querySelector('b')?.textContent).toBe('—')
      expect(cost(section).textContent).not.toContain('$')
    })

    it('says how many teams the figure leaves out when some report usage and some do not', async () => {
      open(TOP, { progressNoUsageTeams: ['site'] })
      const section = await region()
      await waitFor(() => expect(cost(section)).toHaveTextContent('1 of 2 teams reports no token usage; the figure leaves it out'))
      expect(cost(section).querySelector('b')?.textContent).toMatch(/^\$\d+$/)
    })

    it('shows a dash named not known for the team whose cost is not known, and a figure for the others', async () => {
      open(TOP, { progressNoUsageTeams: ['site'] })
      const section = await region()
      const row = (name: string) => within(section).getByText(name).closest('.op-team') as HTMLElement
      await waitFor(() => expect(within(row('site')).getByRole('img', { name: 'not known' })).toHaveTextContent('—'))
      expect(row('site').textContent).not.toContain('$')
      expect(within(row('App')).queryByRole('img', { name: 'not known' })).toBeNull()
      expect(row('App').querySelector('.op-cost')?.textContent).toMatch(/^[$][0-9]+$/)
    })

    it('says nothing of it when every team reports usage', async () => {
      open(TOP)
      const section = await region()
      await waitFor(() => expect(cost(section).querySelector('b')?.textContent).toMatch(/^\$\d+$/))
      expect(cost(section).querySelectorAll('span')).toHaveLength(1)
    })

    it('says it in Japanese', async () => {
      locale = 'ja'
      open(TOP, { progressNoUsageTeams: ['site'] }, 'ja')
      const section = await region()
      await waitFor(() => expect(within(section).getByText('費用').parentElement).toHaveTextContent('2 チーム中 1 チームがトークンの使用量を報告していないため、その費用は含まれていません'))
      expect(within(section).getByRole('img', { name: '不明' })).toHaveTextContent('—')
    })
  })

  it('draws a bar for each day of the period, and a row for each team with what it merged', async () => {
    open(TOP)
    const section = await region()
    await waitFor(() => expect(within(section).getAllByRole('listitem')).toHaveLength(7))
    expect(document.querySelectorAll('.op-team')).toHaveLength(2)
    expect(within(section).getByText('Teams')).toBeInTheDocument()
  })

  it('asks for the period that is chosen, and draws that many days', async () => {
    const user = userEvent.setup()
    open(TOP)
    const section = await region()
    await waitFor(() => expect(within(section).getAllByRole('listitem')).toHaveLength(7))
    await user.click(within(section).getByRole('button', { name: '30 days' }))
    await waitFor(() => expect(within(section).getAllByRole('listitem')).toHaveLength(30))
    expect(within(section).getByRole('button', { name: '30 days' })).toHaveAttribute('aria-pressed', 'true')
    expect(within(section).getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'false')
  })

  it('draws a bar and no number before the node has answered', async () => {
    let answer: () => void = () => undefined
    const gate = new Promise<void>((resolve) => {
      answer = resolve
    })
    const node = createTestNode({ chart: 'sample', activity: true, progress: true, now: NOW })
    const handle = node.handle
    node.handle = async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname.endsWith('/progress')) await gate
      return handle(request)
    }
    renderApp({ path: TOP, locale: 'en', node, enrolled: true })
    const section = await region()
    expect(section.querySelectorAll('.op-figure b .skeleton').length).toBeGreaterThan(0)
    expect(within(section).getByText('Merged')).toBeInTheDocument()
    expect([...section.querySelectorAll('.op-figure b')].every((one) => one.textContent === '')).toBe(true)
    answer()
    await waitFor(() => expect(section.querySelectorAll('.op-figure b .skeleton')).toHaveLength(0))
  })

  it('says which team could not be read and why, by the code the node gave, with a button to read again, and still draws the others', async () => {
    open(TOP, { progressUnavailableTeam: 'site' })
    const section = await region()
    expect(await within(section).findByText('The numbers of site could not be read. This node could not get an answer from the team’s node.')).toBeInTheDocument()
    expect(within(section).queryByText(/did not answer/)).not.toBeInTheDocument()
    expect(within(section).getByRole('button', { name: 'Read again' })).toBeInTheDocument()
    expect(document.querySelectorAll('.op-team')).toHaveLength(1)
  })

  it('says the numbers could not be read, and offers to read again, when the node fails', async () => {
    open(TOP, { progressFailsWith: 503 })
    expect(await screen.findByText('The numbers could not be read.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Read again' })).toBeInTheDocument()
  })

  it.each([403, 404])('is not there when the node answers %i: the numbers are the owner’s', async (status) => {
    open(TOP, { progressFailsWith: status })
    await screen.findByRole('heading', { level: 3, name: 'Targets' })
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Progress' })).not.toBeInTheDocument())
  })

  it('is not there on a node without the route', async () => {
    open(TOP, { progress: false })
    await screen.findByRole('heading', { level: 3, name: 'Targets' })
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Progress' })).not.toBeInTheDocument())
  })

  it('is on the top unit only: a unit below it has none', async () => {
    open('/org/acme/app?tab=goal')
    await screen.findByRole('heading', { level: 3, name: 'Targets' })
    expect(screen.queryByRole('region', { name: 'Progress' })).not.toBeInTheDocument()
  })

  it('says it in Japanese, with the owner’s words', async () => {
    locale = 'ja'
    open(TOP, {}, 'ja')
    const section = await region()
    for (const word of ['マージ', 'リバート', '動いたメンバー', '稼働', '費用', 'チーム']) expect(within(section).getAllByText(word).length).toBeGreaterThan(0)
    expect(within(section).getByRole('button', { name: '7 日' })).toBeInTheDocument()
  })

  it('says in Japanese why a team could not be read, by the code the node gave', async () => {
    locale = 'ja'
    open(TOP, { progressUnavailableTeam: 'site' }, 'ja')
    const section = await region()
    expect(await within(section).findByText('site の数字を読み込めませんでした。このノードは、チームのノードから答えを得られませんでした。')).toBeInTheDocument()
  })
})
