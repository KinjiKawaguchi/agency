export const chartEdit = {
  doneSettings: 'Back to chart',
  add: 'Add', addTo: (name: string) => `Add to ${name}`, team: 'Subteam', teamName: 'Team name',
  seat: 'Member', seatName: 'Name or role', seatHint: 'After approval the chart shows this seat as not joined. You can send an invitation link from there.',
  agent: 'Agent', name: 'Name', job: 'Job', jobHint: 'Review', product: 'Product', model: 'Model', effort: 'Reasoning', brief: 'Instructions', unset: 'Not set',
  head: 'Head', also: 'Someone from another team can head this one too.', choose: 'Choose',
  teamChanges: (name: string) => `Change the parent team or head of ${name}`,
  move: (name: string) => `Move ${name}`, place: 'Move to', drag: 'Drag or choose a destination',
  remove: (name: string) => `Take ${name} out of the team`, restore: (name: string) => `Bring ${name} back`,
  undo: (name: string) => `Undo changing ${name}`, undoAdd: (name: string) => `Undo adding ${name}`,
  rename: (name: string) => `Rename ${name}`, change: 'Change',
  takenTeam: 'A team already has that name.', takenMember: 'Someone in this team already has that name.',
  invalid: 'Use one printable line of up to 80 characters.', failed: 'This change does not fit the draft. Check the name and the place.',
  unavailable: 'The node could not give the organization for editing.', again: 'Try again',
  changed: 'Changed', moved: 'Moved', added: 'Added', count: (n: number) => n === 1 ? '1 change' : `${n} changes`,
  check: 'Check', hardware: 'You may need a device that keeps its key in hardware.',
  discardTitle: 'Discard the changes?', discard: 'Discard changes', keep: 'Keep editing',
  unsaved: 'These changes are only in this browser. Leaving will lose them.',
  stale: 'The organization has changed. If you have edits, choose Check to rebuild the draft.',
  conflict: (what: string) => `Undo this change first. ${what}`,
}

declare module '../words' {
  interface EnglishWords {
    chartEdit: typeof chartEdit
  }
}
