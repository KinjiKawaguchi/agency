// The region of the org screen that says which version of the org's definition each node of the org holds (docs/glossary.md, "Convergence").
import type { ReasonCode } from '../../api/clientApi'

export const convergence = {
  title: 'Versions of the org’s definition',
  what: 'the versions of the org’s definition',
  loading: 'Asking the org’s nodes which version they hold.',
  newest: (version: number) => `The newest is version ${version}.`,
  newestSince: (version: number, when: string) => `The newest is version ${version}, held since ${when}.`,
  thisNode: 'this node',
  upToDate: (version: number) => `Version ${version}, the newest`,
  behind: (version: number, newest: number) => `Version ${version} of ${newest}`,
  tookAt: (when: string) => `took it ${when}`,
  late: 'Behind for more than 10 minutes',
  notOffered: (release: string) => `It runs release ${release}, which does not say which version it holds. Update the node to see it.`,
  /** Why a node could not be read, by the code the node gave; the row's own line names the node, so each stands alone after it. */
  reasons: {
    couldNotReach: 'This node could not get an answer from it.',
    refused: 'It answered with an error.',
    notServed: 'It does not offer which version it holds.',
    badAnswer: 'It gave an answer that could not be used.',
    notAsked: 'This node has not asked it yet.',
    unknown: 'The reason is not known.',
  } satisfies Record<ReasonCode, string>,
  team: {
    applied: (version: number) => `Running, with version ${version} applied`,
    notSaid: 'Running; it has not said which version it applied',
    notStarted: 'Not running: it does not start or does not answer',
    notConfigured: 'Placed on this node, which is not set up to run it',
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    convergence: typeof convergence
  }
}
