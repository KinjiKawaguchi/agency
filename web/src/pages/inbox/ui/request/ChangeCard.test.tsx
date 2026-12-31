import { render, screen } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import type { HeldChange } from '@/entities/root-change'
import { NO_NAMES, type HeldNames } from '@/entities/root-change-wording'
import { ChangeCard } from './ChangeCard'

const NAMES: HeldNames = {
  ...NO_NAMES,
  unit: (org, id) => (org === 'acme' && id === 'web' ? 'Web' : undefined),
  team: (org, id) => (org === 'acme' && id === 'app' ? 'App' : undefined),
  kpi: (org, id) => (org === 'acme' && id === 'signups' ? 'Sign-ups' : undefined),
}
const change = (fields: Partial<HeldChange>): HeldChange => ({ id: 'c', org: 'acme', receivedAt: '2026-12-10T00:00:00Z', what: 'the node’s english', ...fields })

/** The lines of the card: the name on it, what stands under the name, and each field with its value; nothing for no card. */
function cardOf(one: HeldChange, names: HeldNames = NAMES): readonly string[] {
  const { unmount } = render(
    <I18nProvider initial="en">
      <ChangeCard change={one} names={names} orgLabel="Acme" />
    </I18nProvider>,
  )
  const card = document.querySelector('.change-card')
  const lines = card === null ? [] : [...card.querySelectorAll('.change-who b, .change-who small, dl > div')].map((line) => (line.tagName === 'DIV' ? [...line.children].map((part) => part.textContent).join(': ') : (line.textContent ?? '')))
  unmount()
  return lines
}

describe('the card of a change that waits for the signature', () => {
  it.each<[string, Partial<HeldChange>, readonly string[]]>([
    ['a new member', { kind: 'addMember', member: 'carol', label: 'Carol' }, ['Carol', 'carol', 'Added to: Acme']],
    ['a seat that is taken', { kind: 'claimSeat', member: 's1', label: 'iPhone', device: 'd1' }, ['Added to: Acme', 'Device: d1', 'Name: iPhone']],
    ['a device added', { kind: 'addDevice', member: 'bob', label: 'iPhone', device: 'd1' }, ['bob', 'Device: d1', 'Name: iPhone']],
    ['a device removed', { kind: 'removeDevice', member: 'bob', device: 'd1' }, ['bob', 'Device: d1']],
    ['a device renamed', { kind: 'renameDevice', member: 'bob', device: 'd1', label: 'Work' }, ['bob', 'Device: d1', 'Name: Work']],
    ['a new KPI', { kind: 'addKpi', newKpi: { label: 'Sign-ups', goodWhen: 'higher', unit: 'count' } }, ['KPI: Sign-ups']],
    ['an aim', { kind: 'setAim', member: 'alice', team: 'app', epic: 'P-12', kpi: 'signups', replaces: 'revenue' }, ['Team: App', 'Project: P-12', 'In place of the KPI: revenue', 'KPI: Sign-ups']],
    ['an aim taken off', { kind: 'clearAim', member: 'alice', team: 'app', epic: 'P-12', kpi: 'signups' }, ['Team: App', 'Project: P-12', 'KPI: Sign-ups']],
    ['a target', { kind: 'setTarget', member: 'alice', unit: 'web', kpi: 'signups', value: '500', by: '2026-12-31' }, ['Unit: Web', 'KPI: Sign-ups', 'Value: 500', 'By: 2026-12-31']],
    ['a target taken off', { kind: 'clearTarget', member: 'alice', unit: 'web', kpi: 'signups' }, ['Unit: Web', 'KPI: Sign-ups']],
    ['a weekly budget', { kind: 'setUnitBudget', member: 'alice', unit: 'web', weeklyBudgetUsd: 0 }, ['Unit: Web', 'Weekly budget (US dollars): 0']],
    ['a weekly budget taken away', { kind: 'clearUnitBudget', member: 'alice', unit: 'web' }, ['Unit: Web']],
    ['who may write to a team', { kind: 'setTalkCustody', member: 'alice', team: 'app', custody: ['hardware'] }, ['Team: App']],
    ['an agent’s change to a unit', { kind: 'unitChange', member: 'bot-1', unit: 'web', changes: ['add member erin (Erin)'] }, ['Unit: Web']],
  ])('holds the fields of %s', (_, fields, lines) => {
    expect(cardOf(change(fields))).toEqual(lines)
  })

  it('is not drawn for a change with no field it can show, whose sentence says it all', () => {
    expect(cardOf(change({ kind: 'rotateMoon', member: 'alice' }))).toEqual([])
    expect(cardOf(change({ kind: 'addDevice' }))).toEqual([])
  })

  it('says an id where the definition holds no name for it, and somebody’s text only made printable', () => {
    expect(cardOf(change({ kind: 'clearTarget', unit: 'other', kpi: 'x' }))).toEqual(['Unit: other', 'KPI: x'])
    const [name, id] = cardOf(change({ kind: 'addMember', member: 'ca\u202Erol', label: 'Ca\u202Erol' }))
    expect(`${name}${id}`).not.toContain('\u202E')
    expect(cardOf(change({ kind: 'setAim', team: 'app', epic: 'P\u202E-12', kpi: 'signups' })).join()).not.toContain('\u202E')
  })

  it('says a member once whose name is their id, and one with no name by the id', () => {
    expect(cardOf(change({ kind: 'addMember', member: 'carol', label: 'carol' }))).toEqual(['carol', 'Added to: Acme'])
    expect(cardOf(change({ kind: 'addMember', member: 'carol' }))).toEqual(['carol', 'Added to: Acme'])
    expect(screen.queryByText('Carol')).toBeNull()
  })
})
