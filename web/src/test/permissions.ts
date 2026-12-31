import type { OrgPermissions } from '../api/calls/orgPermissions'

export const ownerPermissions: OrgPermissions = {
  org: 'acme', version: 14, kind: 'person', id: 'alice', asOf: '2026-12-30T04:00:00Z',
  groups: [
    { id: 'see', lines: [
      { action: 'readRequests', level: 'can', rule: 'addressee', scope: { team: 'app' } },
      { action: 'readTickets', level: 'can', rule: 'member', scope: { team: 'app' } },
    ] },
    { id: 'work', lines: [
      { action: 'answerFor', level: 'can', rule: 'relay', scope: { team: 'app', party: 'frank' } },
      { action: 'answerFor', level: 'cannot', rule: 'relay', scope: { team: 'app', party: 'frank', custody: 'file' } },
      { action: 'messageAgent', level: 'can', rule: 'teamOwner', scope: { team: 'app', custody: 'hardware' } },
    ] },
    { id: 'change', lines: [
      { action: 'inviteMember', level: 'can', rule: 'rootNode', scope: { org: 'acme' } },
    ] },
    { id: 'org', lines: [
      { action: 'addKpi', level: 'can', rule: 'rootNode', scope: { org: 'acme' } },
      { action: 'removeKpi', level: 'cannot', rule: 'kpiInUse', scope: { org: 'acme', kpi: 'visits' } },
      { action: 'setFirstRecoveryKey', level: 'cannot', rule: 'recoveryKeyExists', scope: { org: 'acme' } },
      { action: 'removeDelegation', level: 'can', rule: 'rootNode', scope: { unit: 'app', alsoRemoves: ['app-ios'] } },
      { action: 'approveHeldUnit', level: 'cannot', rule: 'terminalOnly', scope: { org: 'acme' } },
      { action: 'approveHeldKpi', level: 'cannot', rule: 'terminalOnly', scope: { org: 'acme' } },
    ] },
  ],
}

/** A displayed delegation on the sample chart. A delegated unit is protected even from its holder. */
export const agentPermissions: OrgPermissions = {
  org: 'acme', version: 14, kind: 'agent', id: 'app-lead', asOf: '2026-12-30T04:00:00Z',
  groups: [
    { id: 'see', lines: [] },
    { id: 'work', lines: [
      { action: 'sendRequest', level: 'can', rule: 'agentKey', scope: { team: 'app' } },
      { action: 'answerRequest', level: 'cannot', rule: 'memberDevice', scope: { team: 'app' } },
    ] },
    { id: 'change', units: [{
      kind: 'agent', unit: 'app', wholeSubtree: true, units: ['app-ios'], agents: ['editor', 'tester'], additionalUnits: 50, additionalAgents: 200,
      removableAgents: ['editor', 'tester'], removableSeats: ['design', 'support'], retirementSlots: 30, until: '2027-03-31T14:59:59Z',
      perHour: null, perDay: 20, removalsPerVersion: 3, removalsPerHour: null,
      weeklyBudgetCeilingUsd: 80, weeklyBudgetLimitUsd: 80, weeklyBudgetTotalUsd: 50,
    }], lines: [
      { action: 'editWithinReach', scope: { unit: 'app' }, rule: 'agentUnitKey', level: 'can' },
      { action: 'armUnitChange', scope: { unit: 'app' }, rule: 'arming', level: 'needsApproval' },
      { action: 'setWeeklyBudget', scope: { unit: 'app' }, rule: 'agentUnitKey', level: 'can' },
      { action: 'exceedBudgetLimit', scope: { unit: 'app' }, rule: 'budgetLimit', level: 'cannot' },
      { action: 'removeWithinReach', scope: { unit: 'app', minimum: 1, maximum: 3 }, rule: 'agentUnitKey', level: 'can' },
      { action: 'removeWithinReach', scope: { unit: 'app', minimum: 4, maximum: 4 }, rule: 'removalLimit', level: 'needsApproval' },
      { action: 'changeDelegatedUnit', scope: { unit: 'app' }, rule: 'agentUnitKey', level: 'cannot' },
    ] },
    { id: 'org', lines: [] },
  ],
}
