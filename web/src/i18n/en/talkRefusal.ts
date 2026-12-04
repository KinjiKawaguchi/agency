// What the line under a message of the owner's says when the team's node refused it: one plain sentence for each refusal the node repeats in its own words
// (crates/agency-core/src/conversations/refusal.rs), never the node's own sentence, and the one next step where there is one.
export const talkRefusal = {
  /** The bold lead, with the space that parts it from the sentence after it (Japanese puts none). */
  lead: 'Not delivered. ',
  lines: {
    custody: 'This browser’s key is not kept where this team takes it.',
    expired: 'It expired before the agent took it.',
    takesNone: 'This team is not taking messages now.',
    ownerOnly: 'Only the team owner can write to this team’s agents.',
    noAgent: 'This agent is not taking messages now.',
    runtime: 'The team’s runtime did not take it.',
    node: 'The team’s node did not take it.',
  },
  /** The reason a runtime gives, after its sentence; custody, owner and expired have their own lines above. */
  runtimeBecause: (reason: string) => `The team’s runtime did not take it (${reason}).`,
  runtimeReasons: {
    signature: 'the signature does not match',
    device: 'the browser or app that signs does not match its registration',
    definition: 'it does not match the team’s definition',
    malformed: 'the message is not in the right form',
  },
  howToFix: 'How to fix',
  writeAgain: 'Write again',
  seeAgents: 'See the agents you can talk to',
  /** The sheet that "How to fix" opens, for a key this team does not take: the browser is not removed, since nothing is gained by it. */
  custodySheet: {
    title: 'This browser cannot write to agents',
    why: 'This team takes messages only from the iPhone and Mac apps, whose key is kept in hardware. A browser’s key is not taken in this team’s setting.',
    keep: 'There is no need to remove this browser. Everything else works as before.',
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    talkRefusal: typeof talkRefusal
  }
}
