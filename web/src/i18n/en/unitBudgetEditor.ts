export const unitBudgetEditor = {
  setBudget: 'Set budget',
  editBudget: 'Edit',
  budgetSheetTitle: (unit: string) => `${unit}: weekly budget`,
  budgetInput: 'Budget for one week (US dollars, whole)',
  budgetInvalid: 'Enter a whole number of US dollars, 0 or more.',
  budgetRoot: 'This is the top unit.',
  budgetParentUnset: (parent: string) => `The unit above (${parent}) has no weekly budget yet.`,
  budgetParent: (parent: string, cap: string, others: string) => `The unit above (${parent}) has a budget of ${cap}; ${others} is given to the other units.`,
  budgetDraftOver: (total: string, cap: string) => `This value gives ${total} in total, above the parent unit's budget of ${cap}. You can still ask for the change.`,
  requestBudgetChange: 'Ask for the change',
  cancelBudgetChange: 'Cancel',
  removeBudget: 'Remove the budget',
  waitingSignature: 'Waiting for a signature',
  budgetSetting: (amount: string) => `A change of the weekly budget to ${amount} waits for the root key's signature.`,
  budgetRemoving: "Taking the weekly budget off waits for the root key's signature.",
  budgetStays: (amount: string) => `Until it is signed, the budget stays ${amount}.`,
  budgetStaysUnset: 'Until it is signed, this unit has no weekly budget.',
  budgetInInbox: 'It is listed under Needs a signature in the inbox.',
  budgetBusy: 'The node cannot take it right now. Wait a moment and send this again.',
  budgetRefused: (reason: string) => `The node refused it: ${reason}`,
  heldOverAllocation: "Once signed, more is given than this unit's budget",
  heldOverAllocationDetail: (given: string, cap: string) => `The units below have ${given} in total; this unit's budget will be ${cap}.`,
  overAllocation: "More is given than this unit's budget",
  overAllocationDetail: (given: string, cap: string) => `The units below have ${given} in total; this unit's budget is ${cap}.`,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitBudgetEditor: typeof unitBudgetEditor
  }
}
