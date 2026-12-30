import { render, screen, within } from '@testing-library/react'
import type { UsageWindow } from '../api/clientApi'
import { I18nProvider } from '../i18n'
import { SubscriptionCard } from './SubscriptionCard'

const HOUR = 3_600_000
const NOW = Date.parse('2026-12-04T12:00:00Z')
const LENGTH: Record<UsageWindow['name'], number> = { fiveHour: 5, sevenDay: 168 }

type Forecast = NonNullable<UsageWindow['forecast']>

/** A window `elapsed` hours into its length with `utilization` used so far, and the forecast the node gave it, if any. */
const reading = (name: UsageWindow['name'], elapsed: number, utilization: number, forecast?: Forecast): UsageWindow => ({
  name,
  lengthHours: LENGTH[name],
  utilization,
  resetsAt: new Date(NOW + (LENGTH[name] - elapsed) * HOUR).toISOString(),
  ...(forecast === undefined ? {} : { forecast }),
})
const at = (hoursFromNow: number): string => new Date(NOW + hoursFromNow * HOUR).toISOString()
const unused = (projectedAtReset: number): Forecast => ({ projectedAtReset, hasPace: true, status: 'unused' })
/** Half of the week gone at 60%: 80% comes at 112 of 168 hours, and the whole allowance at 140. */
const weekAt60 = reading('sevenDay', 84, 60, { projectedAtReset: 120, fullAt: at(56), hasPace: true, status: 'willRunOut' })
/** A quarter of the week gone at 60%: 100% comes at 70 of 168 hours, 28 hours from now. */
const quickWeek = reading('sevenDay', 42, 60, { projectedAtReset: 240, fullAt: at(28), hasPace: true, status: 'willRunOut' })
const fiveHourAt74 = reading('fiveHour', 3, 74, { projectedAtReset: 123, fullAt: at(1), hasPace: true, status: 'willRunOut' })
const source = { id: 'personal', label: 'Personal plan', kind: 'subscription' as const }

function show(props: Partial<Parameters<typeof SubscriptionCard>[0]> & { windows: readonly UsageWindow[] }, locale: 'en' | 'ja' = 'en') {
  return render(
    <I18nProvider initial={locale}>
      <SubscriptionCard source={source} now={NOW} {...props} />
    </I18nProvider>,
  )
}

const facts = (): HTMLElement => document.querySelector('.sub-facts') as HTMLElement

describe('a subscription card', () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(NOW)
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('draws the windows it is given and no other, a bar for each, with the name and the kind', () => {
    show({ windows: [reading('sevenDay', 84, 40)] })
    expect(screen.getByRole('heading', { name: 'Personal plan' })).toBeInTheDocument()
    expect(screen.getByText('Subscription')).toBeInTheDocument()
    expect(screen.getAllByRole('meter')).toHaveLength(1)
    expect(screen.getByText('Weekly window')).toBeInTheDocument()
    expect(screen.queryByText('Five-hour window')).not.toBeInTheDocument()
    expect(screen.queryByText(/has not started/)).not.toBeInTheDocument()
  })

  it('says the usage could not be read when it is given none', () => {
    show({ windows: [] })
    expect(screen.getByText('The usage of this source could not be read.')).toBeInTheDocument()
    expect(screen.queryByRole('meter')).not.toBeInTheDocument()
  })

  it('draws the tick, and its percent, only where the node gave a threshold', () => {
    const { unmount } = show({ windows: [reading('sevenDay', 84, 40)], threshold: 80 })
    expect(document.querySelector('.gauge .limit')).not.toBeNull()
    expect(screen.getByText('Threshold 80%')).toBeInTheDocument()
    unmount()
    show({ windows: [reading('sevenDay', 84, 40)] })
    expect(document.querySelector('.gauge .limit')).toBeNull()
    expect(screen.queryByText(/^Threshold/)).not.toBeInTheDocument()
  })

  it('says when the pace reaches the threshold, in amber, when that is before the reset', () => {
    show({ windows: [weekAt60], threshold: 80 })
    const fact = within(facts()).getByTitle('When this pace reaches the threshold')
    expect(fact).toHaveTextContent(/^Expected to reach 80% at /)
    expect(fact).toHaveClass('is-amber')
    expect(within(facts()).queryByText(/^About /)).not.toBeInTheDocument()
  })

  it('does not say over at the threshold itself, only past it', () => {
    show({ windows: [reading('sevenDay', 84, 80)], threshold: 80 })
    expect(within(facts()).queryByText('Over 80%')).not.toBeInTheDocument()
  })

  it('says about how much is expected by the reset, not in amber, when the pace stops short of the threshold', () => {
    show({ windows: [reading('sevenDay', 84, 30, unused(60))], threshold: 80 })
    const fact = within(facts()).getByTitle('Expected by the reset')
    expect(fact).toHaveTextContent('About 60% by the reset')
    expect(fact).not.toHaveClass('is-amber')
    expect(within(facts()).queryByTitle('When this pace reaches the threshold')).not.toBeInTheDocument()
  })

  it('says the same with no threshold: the expectation, and never the time of a threshold', () => {
    show({ windows: [reading('sevenDay', 84, 40, unused(80))] })
    expect(within(facts()).getByText('About 80% by the reset')).toBeInTheDocument()
    expect(within(facts()).queryByTitle('When this pace reaches the threshold')).not.toBeInTheDocument()
  })

  it('says when the limit is reached, in amber, and no percent above 100, when the pace passes the whole allowance before the reset', () => {
    show({ windows: [quickWeek] })
    const fact = within(facts()).getByText(/^Expected to reach 100% at /)
    expect(fact).toHaveClass('is-amber')
    expect(fact).toHaveAttribute('title', 'When this pace uses up the whole allowance')
    expect(fact).toHaveTextContent(new RegExp(`^Expected to reach 100% at ${new Date(NOW + 28 * HOUR).toLocaleString('en-US', { month: 'short', day: 'numeric' })}`))
    expect(facts().textContent).not.toMatch(/About|240/)
  })

  it('names the threshold first when the pace reaches it before the limit', () => {
    show({ windows: [quickWeek], threshold: 80 })
    expect(within(facts()).getByText(/^Expected to reach 80% at /)).toBeInTheDocument()
    expect(within(facts()).queryByText(/^Expected to reach 100% at /)).not.toBeInTheDocument()
  })

  it('says no pace fact of a window that is already full: the bar and its percent say it', () => {
    show({ windows: [reading('fiveHour', 2.5, 100, { projectedAtReset: 200, hasPace: true, status: 'willRunOut' })] })
    expect(within(facts()).queryByText(/^(About|Expected to reach|No pace)/)).not.toBeInTheDocument()
    expect(within(facts()).getByTitle(/^Resets /)).toBeInTheDocument()
  })

  it('does not say a window of no length is from before the reset: it has no pace to tell and keeps its reset', () => {
    show({ windows: [{ ...reading('sevenDay', 84, 40), lengthHours: 0 }] })
    expect(screen.queryByText(/from before the reset/)).not.toBeInTheDocument()
    expect(within(facts()).queryByText(/^(About|Expected to reach|No pace)/)).not.toBeInTheDocument()
    expect(within(facts()).getByText(/^Resets .+ left\)$/)).toBeInTheDocument()
  })

  it('says there is no pace yet when too little of the window has passed or nothing is used', () => {
    show({ windows: [reading('sevenDay', 1, 3, { projectedAtReset: 3, hasPace: false, status: 'onPace' })], threshold: 80 })
    expect(within(facts()).getByTitle('Not enough readings to tell the pace yet')).toHaveTextContent('No pace yet')
    expect(within(facts()).queryByText(/^About /)).not.toBeInTheDocument()
  })

  it('says over the threshold, in amber and with no icon, in place of every pace fact, and still draws the tick', () => {
    show({ windows: [reading('sevenDay', 84, 85, { projectedAtReset: 170, fullAt: at(60), hasPace: true, status: 'willRunOut' })], threshold: 80 })
    const over = within(facts()).getByText('Over 80%')
    expect(over).toHaveClass('is-amber')
    expect(over.querySelector('svg')).toBeNull()
    expect(within(facts()).queryByText(/^About /)).not.toBeInTheDocument()
    expect(within(facts()).queryByText('No pace yet')).not.toBeInTheDocument()
    expect(document.querySelector('.gauge .limit')).not.toBeNull()
  })

  it('says when the window resets with the time left, never in amber, and with no time left for another node', () => {
    const { unmount } = show({ windows: [reading('sevenDay', 84, 40)] })
    const reset = within(facts()).getByTitle(/\(3 days 12 hours left\)$/)
    expect(within(reset).getByText(/^Resets .+ \(3 days 12 hours left\)$/)).toBeInTheDocument()
    expect(reset).not.toHaveClass('is-amber')
    unmount()
    show({ windows: [reading('sevenDay', 84, 40)], isOtherNode: true })
    expect(within(facts()).getByText(/^Resets /)).not.toHaveTextContent('left')
  })

  it('says it is the same account as another source, as the node’s own word', () => {
    show({ windows: [reading('sevenDay', 84, 40)], same: [{ source: 'Lab plan', node: 'Studio node' }] })
    expect(screen.getByTitle('The node’s own word; it cannot be checked')).toHaveTextContent('Same as Lab plan on Studio node')
  })

  it('draws the status and what it means only when it is asked to, and says it once', () => {
    const { unmount } = show({ windows: [fiveHourAt74] })
    expect(screen.queryByText('Will run out')).not.toBeInTheDocument()
    expect(screen.queryByText(/every agent on this source stops/)).not.toBeInTheDocument()
    unmount()
    show({ windows: [fiveHourAt74], hasVerdict: true })
    expect(screen.getAllByText('Will run out')).toHaveLength(1)
    expect(screen.getAllByText(/every agent on this source stops/)).toHaveLength(1)
  })

  it('says each status in the node’s word, and draws none for a window the node gave no forecast', () => {
    const statuses = [
      { status: 'unused', tag: 'Will go unused', verdict: /will not be used up/ },
      { status: 'onPace', tag: 'On pace', verdict: /used up around the reset/ },
      { status: 'willRunOut', tag: 'Will run out', verdict: /every agent on this source stops/ },
    ] as const
    for (const { status, tag, verdict } of statuses) {
      const { unmount } = show({ windows: [reading('sevenDay', 84, 40, { projectedAtReset: 80, hasPace: true, status })], hasVerdict: true })
      expect(screen.getByText(tag)).toHaveClass(`tag-${status}`)
      expect(screen.getByText(verdict)).toBeInTheDocument()
      unmount()
    }
    show({ windows: [reading('sevenDay', 84, 40)], hasVerdict: true })
    expect(document.querySelector('.sub-tag')).toBeNull()
    expect(document.querySelector('.sub-verdict')).toBeNull()
  })

  it('says neither "about" nor "no pace yet" when the node does not say whether the window has a pace', () => {
    show({ windows: [reading('sevenDay', 84, 40, { projectedAtReset: 80, status: 'unused' })] })
    expect(within(facts()).queryByText(/^About /)).not.toBeInTheDocument()
    expect(within(facts()).queryByText('No pace yet')).not.toBeInTheDocument()
    expect(within(facts()).getByTitle(/^Resets /)).toBeInTheDocument()
  })

  it('says a reading from before the reset has no pace to tell, and draws no reset time of its own', () => {
    show({ windows: [{ ...reading('sevenDay', 84, 40), resetsAt: new Date(NOW - HOUR).toISOString() }] })
    expect(screen.getByText('Weekly window: the last reading is from before the reset, so there is no forecast yet.')).toBeInTheDocument()
    expect(screen.queryByText(/^Resets /)).not.toBeInTheDocument()
  })

  it('says its facts in Japanese as facts, not sentences', () => {
    show({ windows: [weekAt60], threshold: 80, same: [{ source: '契約B', node: 'ノードB' }] }, 'ja')
    expect(within(facts()).getByTitle('このペースでしきい値に届く時刻')).toHaveTextContent(/ に 80% の見込み$/)
    expect(within(facts()).getByText(/^リセット .+（あと 3 日 12 時間）$/)).toBeInTheDocument()
    expect(screen.getByTitle('ノードの申告で、確かめられません')).toHaveTextContent('ノードB の 契約B と同じ')
    expect(document.body.textContent).not.toMatch(/達します|ごろ/)
  })
})

describe('the title of the limit fact in Japanese', () => {
  it('says what the time is', () => {
    render(
      <I18nProvider initial="ja">
        <SubscriptionCard source={source} now={NOW} windows={[quickWeek]} />
      </I18nProvider>,
    )
    expect(document.querySelector('.sub-facts [title="このペースで枠を使い切る時刻"]')).toHaveTextContent(/ に 100% の見込み$/)
  })
})
