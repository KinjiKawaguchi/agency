import { leastCustodyFor } from './leastCustody'
import { approvalOfferOf, canApproveWith } from './offer'

const ON = { rootApprovals: [] }

describe('who may be offered to approve a held change from this browser', () => {
  it('never a key in a file, whatever the change asks', () => {
    expect(canApproveWith('file', 'file')).toBe(false)
    expect(canApproveWith('browser', 'file')).toBe(true)
    expect(canApproveWith('browser', 'browser')).toBe(true)
    expect(canApproveWith('browser', 'hardware')).toBe(false)
    expect(canApproveWith('hardware', 'hardware')).toBe(true)
  })

  it('asks the hardware for letting browsers write to a team’s agents, and a browser for taking them out', () => {
    expect(leastCustodyFor({ kind: 'setTalkCustody', custody: ['hardware', 'browser'] })).toBe('hardware')
    expect(leastCustodyFor({ kind: 'setTalkCustody', custody: ['hardware'] })).toBe('browser')
    // A switch that does not say which keys may write is read as the one that asks more.
    expect(leastCustodyFor({ kind: 'setTalkCustody' })).toBe('hardware')
  })

  it('asks the hardware for a weekly budget, which the node refuses a browser unless it is made lower', () => {
    expect(leastCustodyFor({ kind: 'setUnitBudget' })).toBe('hardware')
    expect(leastCustodyFor({ kind: 'clearUnitBudget' })).toBe('hardware')
    expect(approvalOfferOf(ON, { kind: 'setUnitBudget' }, 'browser')).toBe('needsHardware')
    expect(approvalOfferOf(ON, { kind: 'clearUnitBudget' }, 'browser')).toBe('needsHardware')
  })

  it('offers no kind no device approves, nor one this page does not know', () => {
    expect(leastCustodyFor({ kind: 'unitChange' })).toBeUndefined()
    expect(leastCustodyFor({ kind: 'addKpi' })).toBeUndefined()
    expect(leastCustodyFor({ kind: 'aNewKind' })).toBeUndefined()
    expect(approvalOfferOf(ON, { kind: 'unitChange' }, 'hardware')).toBe('notApprovable')
  })

  it('offers only toward a node that gives rootApprovals, from a device of the org whose custody is enough', () => {
    expect(approvalOfferOf({}, { kind: 'setTarget' }, 'browser')).toBe('off')
    expect(approvalOfferOf(ON, { kind: 'setTarget' }, 'browser')).toBe('offered')
    expect(approvalOfferOf(ON, { kind: 'addMember' }, 'browser')).toBe('needsHardware')
    expect(approvalOfferOf(ON, { kind: 'addMember' }, 'hardware')).toBe('offered')
    expect(approvalOfferOf(ON, { kind: 'setTarget' }, 'file')).toBe('needsHardware')
    expect(approvalOfferOf(ON, { kind: 'setTarget' }, 'notAdded')).toBe('notAdded')
    expect(approvalOfferOf(ON, { kind: 'setTarget' }, 'checking')).toBe('checking')
  })
})
