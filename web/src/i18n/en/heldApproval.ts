// Approving a change that waits for the root key's signature, from this browser (docs/glossary.md, "Approve a held change"). Loaded with the change's detail (areas/heldApproval.ts).
import type { ReadChange, ReadKind } from '../../api/heldTerms'

/** The fields of a held change the sheet lists, as the approval names them: every one but the change's handle, its org, the node's words and when it came. */
export type ShownField = Exclude<keyof ReadChange, 'id' | 'org' | 'what' | 'receivedAt'>

export const heldApproval = {
  approve: 'Approve here',
  offer: 'This browser can approve this change: it signs an approval of exactly this change, and the root’s node then signs the change with the root key.',
  reading: 'Reading the change from the root’s node…',
  notAdded: 'This browser is not added to this organization, so it cannot approve the change here.',
  notFromHere: 'This change cannot be approved from this browser.',
  needsHardware: 'Approving this change needs a device whose key the hardware keeps: approve it from the iPhone or Android app.',
  sheetTitle: 'Approve this change',
  sheetLead: 'You approve this change exactly as the root’s node holds it:',
  life: 'The approval is taken once, and only within 10 minutes. If another change is signed first, it is taken for nothing.',
  confirm: 'Approve',
  sending: 'Approving…',
  cancel: 'Cancel',
  signed: (version: number, org: string) => `The root’s node signed the change as version ${version} of ${org}.`,
  refused: (reason: string) => `The root’s node did not take the approval: “${reason}”`,
  notTaken: 'The root’s node did not take the approval.',
  busy: 'The root’s node is taking too many approvals now. Try again in a minute.',
  failed: 'The root’s node could not be asked. Nothing was approved.',
  notKnown: 'It is not known whether the approval arrived. Read the held changes again.',
  cannotSign: 'This browser cannot sign the approval: its key could not be read, or it is not added to this organization.',
  retry: 'Try again',
  unconfirmed: 'The approval’s delivery could not be confirmed',
  cannotApproveHere: 'Could not approve from this browser',
  readAgain: 'Read again',
  fields: {
    kind: 'Change', member: 'Member', label: 'Name', device: 'Device', key: 'Key', keyCustody: 'Where the key is kept', team: 'Team', epic: 'Project', kpi: 'KPI', replaces: 'In place of the KPI',
    unit: 'Unit', value: 'Value', by: 'By', weeklyBudgetUsd: 'Weekly budget (US dollars)', after: 'After version', changes: 'What it changes', custody: 'Who may write to the agents',
  } satisfies Record<ShownField, string>,
  kinds: {
    addMember: 'Add a member', addDevice: 'Add a device', removeDevice: 'Remove a device', renameDevice: 'Rename a device', claimSeat: 'A seat becomes a member', setAim: 'Set an aim',
    clearAim: 'Take an aim off', setTarget: 'Set a target', clearTarget: 'Take a target off', setUnitBudget: 'Set a unit’s weekly budget', clearUnitBudget: 'Take a unit’s weekly budget away',
    unitChange: 'An agent’s change to a unit', setTalkCustody: 'Who may write to a team’s agents',
  } satisfies Record<ReadKind, string>,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    heldApproval: typeof heldApproval
  }
}
