// The participants of a unit on its 状態 tab, and the states a person's page gives them. Its Japanese follows the words of the owner's old participants page (`people`) and docs/glossary.md.
export const unitParticipants = {
  title: 'Participants',
  none: 'No team of this unit lists a participant.',
  lanes: { 'needs-you': 'Needs your answer', working: 'Working', waiting: 'Waiting', idle: 'Idle', away: 'Away' },
  since: (time: string) => `since ${time}`,
  // The Apple app draws these two sentences and ties its words to them (UnitParticipantsWordsTieTests); the web does not draw them.
  summary: (working: number, total: number) => `${working} of ${total} participants are working.`,
  waitingOnYou: (count: number) => (count === 1 ? '1 is waiting for your answer.' : `${count} are waiting for your answer.`),
  blocked: {
    title: 'Blocked work',
    reasons: { needsDecision: 'Needs a decision', external: 'Waiting on an outside party', waitingOnPrevious: 'Waiting on earlier work', timeOrEquipment: 'Waiting on time or equipment' },
    since: (when: string) => `since ${when}`,
    unassigned: 'Unassigned',
    more: (count: number) => `Show ${count} more`,
  },
  person: {
    states: { 'needs-you': 'Needs your answer', waiting: 'Waiting' },
    waitingForAnswer: (title: string) => `Waiting for your answer: “${title}”`,
    moreRequests: (count: number) => `+${count} more`,
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitParticipants: typeof unitParticipants
  }
}
