import { render, screen, within } from '@testing-library/react'
import type { PanelRule } from '@/api/calls/unitPlugins'
import { I18nProvider } from '@/i18n'
import { rulesToKeep } from './panelRules'
import { BrokenRule, RuleList } from './RuleLines'

const rule = (changes: Partial<PanelRule> = {}): PanelRule => ({ rule: 'slow', label: 'Answers within', kind: 'atMost', unit: 'seconds', state: 'broken', measure: '2.4', limit: '2', ...changes })
const NAMES = { count: 12, items: ['repo-a', 'repo-b'] }
const list = (rules: PanelRule[], locale: 'en' | 'ja' = 'en') => render(<I18nProvider initial={locale}><RuleList rules={rulesToKeep([{ rules }])} /></I18nProvider>)
const broken = (one: PanelRule, locale: 'en' | 'ja' = 'en') => render(<I18nProvider initial={locale}><BrokenRule one={{ rule: one, standing: 'broken' }} /></I18nProvider>)

describe('a rule that is not kept, on the row of its plugin', () => {
  it('is named with the figures the node gave, each whole', () => {
    broken(rule())
    expect(screen.getByText('Answers within')).toBeInTheDocument()
    for (const figure of [/Now 2\.4 s/, /Limit 2 s/]) expect(screen.getByText(figure)).toHaveClass('unit-plugin-figure')
  })

  it('says that it is not kept in a word too, for one who does not see the mark', () => {
    broken(rule(), 'ja')
    expect(screen.getByText('守れていません')).toHaveClass('sr-only')
  })

  it('gives the names in the supplied order and keeps the full count', () => {
    broken(rule({ beyond: NAMES }), 'ja')
    const names = screen.getByText(/^守れていない: repo-a、repo-b/)
    expect(within(names).getByText('12つ')).toBeInTheDocument()
  })

  it('says nothing of names when there are none, however many the count says', () => {
    broken(rule({ beyond: { count: 3, items: [] } }))
    expect(screen.queryByText(/Not kept:/)).not.toBeInTheDocument()
  })
})

describe('the rules inside a plugin', () => {
  it('says where each stands, in the words of the proposal', () => {
    list(['ok', 'off', 'unknown'].map((state, index) => rule({ rule: `r${index}`, state: state as PanelRule['state'] })), 'ja')
    expect(within(screen.getByRole('list', { name: '守る決まり' })).getAllByRole('listitem').map((one) => one.querySelector('.unit-plugin-rule-state')?.textContent)).toEqual(['守れています', '決めていません', '読めていません'])
  })

  it('keeps the word for one that is kept, whatever names came with it', () => {
    list([rule({ state: 'ok', beyond: NAMES })])
    expect(screen.getByText('Kept')).toBeInTheDocument()
    expect(screen.queryByText('12 in all')).not.toBeInTheDocument()
  })

  it('never draws one that was not read as kept, and makes up no measure for it', () => {
    list([rule({ state: 'unknown', measure: undefined, limit: '5' })])
    expect(screen.getByText('Not read')).toBeInTheDocument()
    expect(screen.queryByText(/Now/)).not.toBeInTheDocument()
    expect(screen.getByText(/Limit 5 s/)).toBeInTheDocument()
  })
})
