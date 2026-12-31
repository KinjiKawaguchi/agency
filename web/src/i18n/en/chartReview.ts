export const chartReview = {
  title: 'Check the changes', cancel: 'Cancel', done: 'Done', lines: 'The node’s words',
  added: 'Add', moved: 'Move', changed: 'Change', crossedOut: 'Take out',
  amount: (label: string, n: number) => `${label} ${n}`,
  after: 'After approval',
  run: (team: string, node: string) => `Start the agents of ${team} on ${node}.`,
  nextStart: (agent: string) => `The new job takes effect the next time ${agent} starts.`,
  start: (agent: string) => `Start ${agent} on the node that runs the team.`,
  invite: (seat: string) => `Select ${seat} on the chart to send an invitation.`,
  tasks: (agent: string) => `Tasks assigned to ${agent} stay. Choose someone to take them on.`,
  reading: 'Checking the changes with the node…',
  mismatch: 'The node’s answer and this list do not match exactly. You cannot approve these changes here.',
  hardware: 'The node requires a device that keeps its key in hardware. Undo the changes that need it to continue here.',
  noKey: 'This browser needs a signing key registered for this organization.',
  busy: 'The machine cannot ask again yet. Check the changes again later.',
  ready: 'Check every change before approving them together with one signature.',
  approve: (n: number) => n === 1 ? 'Approve 1 change' : `Approve ${n} changes`,
  clockBehind: 'This device’s clock is behind. Check its date and time, then try again.',
  sending: 'Approving…', signed: 'Changes approved.', failed: 'The changes could not be approved.',
  unknown: 'The node may have received your approval. Check the result before trying again.',
  before: (machine: string) => `After approving, allow the change on ${machine} only if the code matches.`,
  waiting: (machine: string) => `Compare the code on ${machine}. Allow the change there only if it matches.`,
  notAllowed: 'The prompt was declined or timed out. The changes were not signed.',
  again: (when: string) => `You can ask again from ${when}.`,
  status: 'Check status', outdated: 'The organization has changed. Rebuild this draft on the latest version, then check every change again.',
  rebuild: 'Rebuild draft', conflict: 'These changes no longer fit. Undo conflicting changes or start again.',
}

declare module '../words' {
  interface EnglishWords {
    chartReview: typeof chartReview
  }
}
