// Which of the org's changes each node of the org has, by the numbers of the change history (docs/glossary.md, "Convergence"), as the iPhone and Android apps say it. Their tools and tests read this file; no screen of the web loads it.
import type { ReasonCode } from '../../api/clientApi'

export const convergence = {
  title: 'Which changes each node has',
  what: 'which changes each node has',
  loading: 'Asking the org’s nodes which changes they have.',
  newest: (version: number) => `The newest change is #${version}.`,
  newestSince: (version: number, when: string) => `The newest change is #${version}, held since ${when}.`,
  thisNode: 'this node',
  upToDate: (version: number) => `Up to #${version}, the newest`,
  behind: (version: number, newest: number) => `Up to #${version}. The newest is #${newest}.`,
  tookAt: (when: string) => `took it ${when}`,
  late: 'Behind for more than 10 minutes',
  notOffered: (release: string) => `It runs release ${release}, which does not say which changes it has. Update the node to see it.`,
  /** Why a node could not be read, by the code the node gave; the row's own line names the node, so each stands alone after it. */
  reasons: {
    couldNotReach: 'This node could not get an answer from it.',
    refused: 'It answered with an error.',
    notServed: 'It does not say which changes it has.',
    badAnswer: 'It gave an answer that could not be used.',
    notAsked: 'This node has not asked it yet.',
    unknown: 'The reason is not known.',
  } satisfies Record<ReasonCode, string>,
  team: {
    applied: (version: number) => `Running, with the changes up to #${version}`,
    notSaid: 'Running; it has not said which changes it applied',
    notStarted: 'Not running: it does not start or does not answer',
    notConfigured: 'Placed on this node, which is not set up to run it',
  },
}
