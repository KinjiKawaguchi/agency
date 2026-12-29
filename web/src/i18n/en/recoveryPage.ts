/** The page of the recovery key: whether an org has one, what its words are for, and how they are made. The words themselves are never on it. */
export const recoveryPage = {
  title: (org: string) => `Recovery key of ${org}`,
  made: 'Made',
  notMade: 'Not made',
  why: (org: string) => `If this machine breaks, ${org} can be moved to a new one with a backup of its data and the 24 words on paper.`,
  moving: {
    label: 'How the move goes',
    text: 'The words alone are not enough. First put a backup of this node’s data back on the new machine. Another node of the organization needs no backup. Type the words there, and a wait of 72 hours begins. After it, type them once more on the same machine and the organization moves. If nobody you know started it, cancel it from this machine meanwhile.',
  },
  picture: {
    label:
      'The terminal of this machine shows 24 words, and they are written on paper. When the machine breaks, the backup is put back on a new machine, the words from the paper are typed into its terminal, and the organization moves there.',
    here: 'This machine',
    there: 'A new machine',
    terminal: 'Terminal',
    paper: 'Paper',
    moved: 'Moving the org',
  },
  make: {
    title: 'How to make it',
    open: 'Take paper and a pen, and open a terminal on the machine that runs this node.',
    run: 'Run this command.',
    write: 'Write the 24 words it shows on the paper, by their numbers. They are shown only this once. If you lose this paper, you cannot make a new recovery key.',
    check: 'Type the three words it asks for. That is all.',
    keep: 'Keep the paper in a safe place away from that machine.',
  },
  keeping: { label: 'How to keep it', text: 'Whoever knows the words can begin to move the organization to another machine. Take no photo of them and keep them in no file.' },
  again: {
    title: 'Make it again',
    aboutLabel: 'About making it again',
    about: 'Do this when someone may have seen the words. It needs the words you have now, and the new ones hold after a wait of 72 hours. Delegations to people and agents are cleared then: delegate again if you use them.',
    show: 'Show the steps',
    hide: 'Close',
    open: 'You need the words you have now. Take the paper they are on, a new paper and a pen, and open a terminal on the machine that runs this node.',
    run: 'Run this command, and type the words you have now.',
    write: 'Write the 24 new words it shows on the new paper, by their numbers. They are shown only this once.',
    check: 'Type the three new words it asks for. A wait of 72 hours begins.',
    finish: 'After the 72 hours, run this command and type the words from the old paper. From then on the new words hold.',
    keep: 'Until then the old words hold: keep both papers, and do not change the organization. A change that the root key signs ends this, and you begin again. Afterwards keep the new one in a safe place away from that machine.',
  },
  started: {
    titles: {
      moving: (org: string) => `A move of ${org} to another machine was started`,
      replacing: (org: string) => `A change of the recovery key of ${org} was started`,
      other: (org: string) => `A recovery of ${org} was started`,
    },
    used: 'The recovery key was used.',
    /** The same, with when it can be finished and what that does. */
    usedUntil: {
      moving: (time: string) => `The recovery key was used. From ${time} it can be finished, and then this machine no longer manages the organization.`,
      replacing: (time: string) => `The recovery key was used. From ${time} it can be finished, and then the words you have now no longer hold.`,
      other: (time: string) => `The recovery key was used. From ${time} it can be finished.`,
    },
    cancel: 'If nobody you know did this, cancel it with this command on the machine that runs this node.',
    details: 'What was started',
  },
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    recoveryPage: typeof recoveryPage
  }
}
