import { removalOutcomeOf, type RemovalStep } from './removalOutcome'

const applied = (org: string): RemovalStep => ({ kind: 'taken', org, answer: { status: 'done' }, isDelivered: false })
const delivered = (org: string): RemovalStep => ({ kind: 'taken', org, answer: { status: 'done' }, isDelivered: true })
const pending = (org: string): RemovalStep => ({ kind: 'taken', org, answer: { status: 'pending' }, isDelivered: false })
const unknown = (org: string, message: string): RemovalStep => ({ kind: 'taken', org, answer: { status: 'unknown', message }, isDelivered: false })
const lost = (org: string): RemovalStep => ({ kind: 'notKnown', org })
const failed = (org: string, failure: unknown = new Error('no')): RemovalStep => ({ kind: 'failed', org, failure })

describe('what a removal came to', () => {
  it('is removed where the list read again no longer has the device, whatever the answer was', () => {
    const outcome = removalOutcomeOf([applied('acme'), lost('club'), pending('beta')], [])
    expect(outcome.removedFrom).toEqual(['acme', 'club', 'beta'])
    expect(outcome).toMatchObject({ isHandedOn: false, isNotKnown: false, isPendingRoot: false, messages: [], failed: undefined })
  })

  it('is never removed from an org whose change failed, nor when the list could not be read', () => {
    expect(removalOutcomeOf([applied('acme'), failed('club')], []).removedFrom).toEqual(['acme'])
    expect(removalOutcomeOf([applied('acme')], undefined).removedFrom).toEqual([])
  })

  it('is not known where the answer was lost and the list still has the device', () => {
    expect(removalOutcomeOf([lost('acme')], ['acme']).isNotKnown).toBe(true)
    expect(removalOutcomeOf([lost('acme')], ['club']).isNotKnown).toBe(false)
  })

  it('is not known when the list could not be read after a lost answer or an applied change, and handed on after a delivered one', () => {
    expect(removalOutcomeOf([lost('acme')], undefined).isNotKnown).toBe(true)
    expect(removalOutcomeOf([applied('acme')], undefined)).toMatchObject({ isNotKnown: true, isHandedOn: false })
    expect(removalOutcomeOf([delivered('acme')], undefined)).toMatchObject({ isNotKnown: false, isHandedOn: true })
  })

  it('is handed on where a change the node took is still listed', () => {
    expect(removalOutcomeOf([applied('acme'), delivered('club')], ['club'])).toMatchObject({ removedFrom: ['acme'], isHandedOn: true, isNotKnown: false })
    expect(removalOutcomeOf([applied('acme')], ['club']).isHandedOn).toBe(false)
  })

  it('says the root’s wait and the node’s own words only where the device is still listed', () => {
    expect(removalOutcomeOf([pending('acme'), unknown('club', 'queued'), unknown('beta', 'queued')], ['acme', 'club', 'beta'])).toMatchObject({ isPendingRoot: true, messages: ['queued'], isHandedOn: false })
    expect(removalOutcomeOf([pending('acme'), unknown('club', 'queued')], [])).toMatchObject({ isPendingRoot: false, messages: [] })
  })

  it('keeps the first failure', () => {
    const first = new Error('first')
    expect(removalOutcomeOf([applied('acme'), failed('club', first), failed('beta')], ['club', 'beta']).failed).toEqual({ kind: 'failed', org: 'club', failure: first })
  })
})
