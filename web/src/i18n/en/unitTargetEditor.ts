export const unitTargetEditor = {
  setTarget: 'Set a target',
  editTarget: 'Edit',
  editTargetFor: (name: string) => `Edit target for ${name}`,
  sheetTitle: (unit: string) => `${unit}: target`,
  kpiInput: 'KPI',
  valueInput: 'Value',
  dayInput: 'Deadline',
  valueForm: 'Write a number, with a dot and up to 6 digits after it.',
  valueTrailingZero: 'Write 41.5, not 41.50.',
  valueDuration: 'Write days, hours and minutes, such as 2d, 1.5h, 1h 30m or 45m.',
  dayInvalid: 'Choose a date',
  requestChange: 'Ask for the change',
  cancelChange: 'Cancel',
  removeTarget: 'Remove the target',
  durationHint: 'such as 2d, 1.5h, 45m',
  waitingSetting: (kpi: string, value: string, date: string) => `A change of the target for ${kpi} to ${value} by ${date} waits for the root key's signature.`,
  waitingRemoving: (kpi: string) => `Taking the target for ${kpi} off waits for the root key's signature.`,
  waitingUnknown: 'A change of a target waits for the root key\'s signature.',
  /** In place of the lines, when more than one waits. */
  waitingMany: (count: number) => `${count} changes of targets wait for the root key's signature`,
  stays: (value: string) => `Until it is signed, the target stays ${value}.`,
  staysUnset: 'Until it is signed, this unit has no target for this KPI.',
  inInbox: 'It is listed in the inbox.',
  notChanged: 'The target was not changed.',
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitTargetEditor: typeof unitTargetEditor
  }
}
