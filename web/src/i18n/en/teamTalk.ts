// Who may write to a team's agents, as its owner sees and changes it on the team's status tab.

export const teamTalk = {
  title: 'Who may write to its agents',
  orgSaysNothing: 'The org has not decided yet. The team’s node follows its own setting.',
  hardwareOnly: 'Only browsers and apps that keep their key in hardware.',
  browsersToo: 'Browsers too, besides apps that keep their key in hardware.',
  letBrowsers: 'Let browsers write',
  onlyHardware: 'Only hardware',
  browserCaution: 'Let browsers write only where no agent runs on the same machine as your browser: a program there may read the browser’s key.',
  waitingBrowsers: 'Waiting for the root key: browsers can write once it is signed.',
  waitingHardware: 'Waiting for the root key: only hardware writes once it is signed.',
  signOn: 'To sign it, run this on the root key’s node, which asks for your presence:',
  copy: 'Copy',
  copied: 'Copied.',
  refused: (reason: string) => `Not changed: ${reason}`,
  busy: 'The node is busy. Try again in a moment.',
}

declare module '../words' {
  interface EnglishWords {
    teamTalk: typeof teamTalk
  }
}
