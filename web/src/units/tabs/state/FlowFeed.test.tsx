import { render, screen, within } from '@testing-library/react'
import type { TaggedEvent } from '../../../activity/stream'
import { I18nProvider } from '../../../i18n'
import { FlowFeed } from './FlowFeed'

const at = (minutes: number): string => new Date(Date.UTC(2026, 10, 24, 9, minutes)).toISOString()
const events: TaggedEvent[] = [
  { org: 'acme', team: 'app', event: { id: 'e1', at: at(1), kind: 'itemAdded', ref: 'A-1', title: 'Plan', assignee: 'Bob' } },
  { org: 'acme', team: 'app', event: { id: 'e2', at: at(2), kind: 'statusChanged', ref: 'A-1', title: 'Plan', from: 'next', to: 'inProgress' } },
  { org: 'acme', team: 'app', event: { id: 'e3', at: at(3), kind: 'prOpened', ref: 'A-1', title: 'Plan' } },
  { org: 'acme', team: 'app', event: { id: 'e4', at: at(4), kind: 'prMerged', ref: 'A-1', title: 'Plan' } },
  { org: 'acme', team: 'app', event: { id: 'e5', at: at(5), kind: 'message', from: 'Bob', to: 'Ann', summary: 'Look at A-1' } },
  { org: 'acme', team: 'app', event: { id: 'e6', at: at(6), kind: 'message', from: 'Ann', to: 'Bob', summary: '' } },
]
const labels = new Map([['acme/app', 'App']])

function show(props: Partial<Parameters<typeof FlowFeed>[0]> = {}, locale: 'en' | 'ja' = 'en') {
  return render(
    <I18nProvider initial={locale}>
      <FlowFeed events={events} teamLabels={labels} isReading={false} unread={[]} {...props} />
    </I18nProvider>,
  )
}
const rows = (): string[] => [...document.querySelectorAll('.us-row')].map((row) => row.querySelector('.us-body')?.textContent ?? '')

describe('the flow of what happened', () => {
  it('says each kind of event in its own words, newest first', () => {
    show()
    expect(rows()).toEqual([
      'Ann → Bob a message',
      'Bob → AnnLook at A-1',
      'A-1: a pull request was mergedPlan',
      'A-1: a pull request was openedPlan',
      'A-1: Next → In progressPlan',
      'A-1 was added (for Bob)Plan',
    ])
  })

  it('says them in Japanese with the owner’s words', () => {
    show({}, 'ja')
    expect(rows()).toEqual([
      'Ann → Bob にメッセージ',
      'Bob → AnnLook at A-1',
      'A-1 をマージしましたPlan',
      'A-1 を出しましたPlan',
      'A-1 が 次にやる → 作業中Plan',
      'A-1 を足しました（担当 Bob）Plan',
    ])
  })

  it('names the team on a row only when the unit has several', () => {
    show()
    expect(document.querySelector('.us-tag')).toBeNull()
  })

  it('names it when there are several', () => {
    show({ teamLabels: new Map([['acme/app', 'App'], ['acme/web', 'Web']]) })
    expect(document.querySelectorAll('.us-tag')).toHaveLength(6)
    expect(document.querySelector('.us-tag')?.textContent).toBe('App')
  })

  it('shows only the newest forty', () => {
    const many: TaggedEvent[] = Array.from({ length: 45 }, (_, index) => ({ org: 'acme', team: 'app', event: { id: `m${index}`, at: at(index), kind: 'prOpened', ref: `R-${index}`, title: 't' } }))
    show({ events: many })
    expect(rows()).toHaveLength(40)
    expect(rows()[0]).toContain('R-44')
    expect(rows().at(-1)).toContain('R-5')
  })

  it('is a placeholder while a feed is being read and nothing has come, not “nothing happened”', () => {
    show({ events: [], isReading: true })
    expect(screen.queryByText('Nothing has happened in this unit yet.')).not.toBeInTheDocument()
    expect(document.querySelector('.us-row')).toBeNull()
  })

  it('says nothing has happened only when every feed was read and none failed', () => {
    show({ events: [], unread: ['App'] })
    expect(screen.queryByText('Nothing has happened in this unit yet.')).not.toBeInTheDocument()
    expect(within(document.body).getByText('What happened in App cannot be read yet.')).toBeInTheDocument()
  })

  it('names the teams it could not read below what it has, never as a quiet team', () => {
    show({ unread: ['App', 'Web'] })
    expect(screen.getByText('What happened in App and Web cannot be read yet.')).toBeInTheDocument()
    expect(rows()).toHaveLength(6)
  })

  it('says nothing has happened for a unit whose feeds were read and are empty', () => {
    show({ events: [] })
    expect(screen.getByText('Nothing has happened in this unit yet.')).toBeInTheDocument()
  })
})
