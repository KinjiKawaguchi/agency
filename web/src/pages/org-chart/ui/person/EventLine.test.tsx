import { render } from '@testing-library/react'
import type { ActivityEvent } from '@/api/activityApi'
import { I18nProvider } from '@/i18n'
import { EventLine } from './EventLine'

const at = '2026-11-24T09:01:00Z'
const EVENTS: ActivityEvent[] = [
  { id: 'e1', at, kind: 'itemAdded', ref: 'A-1', title: 'Plan', assignee: 'Bob' },
  { id: 'e2', at, kind: 'statusChanged', ref: 'A-1', title: 'Plan', from: 'next', to: 'inProgress' },
  { id: 'e3', at, kind: 'prOpened', ref: 'A-1', title: 'Plan' },
  { id: 'e4', at, kind: 'prMerged', ref: 'A-1', title: 'Plan' },
  { id: 'e5', at, kind: 'message', from: 'Bob', to: 'Ann', summary: 'Look at A-1' },
  { id: 'e6', at, kind: 'message', from: 'Ann', to: 'Bob', summary: '' },
]
const said = (event: ActivityEvent, locale: 'en' | 'ja' = 'en') => render(<I18nProvider initial={locale}><EventLine event={event} /></I18nProvider>).container.textContent

describe('what an event says', () => {
  it('is said for each kind in its own words', () => {
    expect(EVENTS.map((event) => said(event))).toEqual([
      'A-1 was added (for Bob)Plan',
      'A-1: Next → In progressPlan',
      'A-1: a pull request was openedPlan',
      'A-1: a pull request was mergedPlan',
      'Bob → AnnLook at A-1',
      'Ann → Bob a message',
    ])
  })

  it('is said in Japanese with the owner’s words', () => {
    expect(EVENTS.map((event) => said(event, 'ja'))).toEqual([
      'A-1 を足しました（担当 Bob）Plan',
      'A-1 が 次にやる → 作業中Plan',
      'A-1 を出しましたPlan',
      'A-1 をマージしましたPlan',
      'Bob → AnnLook at A-1',
      'Ann → Bob にメッセージ',
    ])
  })

  it('has a mark for each character of a name that hides or reorders a line, where the names are the runtime’s', () => {
    const hiding = String.fromCodePoint(0x202e)
    const words = said({ id: 'm1', at, kind: 'message', from: `gh${hiding}ost`, to: `to${hiding}o`, summary: '' })
    expect(words).toContain('gh?ost → to?o')
    expect(words).not.toContain(hiding)
  })
})
