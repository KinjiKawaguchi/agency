// Who may write to a team's agents, as its owner sees and changes it on the team's status tab.
import type { Around } from './around'

export const teamTalk = {
  title: 'Who may write to its agents',
  orgSaysNothing: 'The org has not said: the team’s node decides, and takes only browsers and apps that keep their key in hardware unless it was set to take more.',
  hardwareOnly: 'Only browsers and apps that keep their key in hardware.',
  browsersToo: 'Browsers too, besides apps that keep their key in hardware.',
  letBrowsers: 'Let browsers write',
  onlyHardware: 'Only hardware',
  browserCaution: 'Let browsers write only where no agent runs on the same machine as your browser: a program there may read the browser’s key.',
  waitingBrowsers: 'Waiting for the root key: browsers can write once it is signed.',
  waitingHardware: 'Waiting for the root key: only hardware writes once it is signed.',
  signOn: ['Sign it on the root key’s node, where it asks for your presence: run ', ' there.'] satisfies Around,
  refused: (reason: string) => `Not changed: ${reason}`,
  busy: 'The node is busy. Try again in a moment.',
}

declare module '../words' {
  interface EnglishWords {
    teamTalk: typeof teamTalk
  }
}
