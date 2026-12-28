// The Client API between the web client and its home node (docs/protocol.md, "Client API").
// Its types are generated from the Rust types in `bindings/` and are never edited by hand. The only
// types defined here are the client's own: the arguments of a decision call.
import type { AnswerWith } from './teamview'

// The types of each feature are its module's (`calls/`); they are said here too, so that a screen has one place to take a type from.
export type * from './calls'

export type { About } from '../../../bindings/About'
export type { AccountRef } from '../../../bindings/AccountRef'
export type { NodeInfo } from '../../../bindings/NodeInfo'
export type { Envelope } from '../../../bindings/Envelope'
export type { Signed } from '../../../bindings/Signed'
export type { Priority } from '../../../bindings/Priority'
export type { PriorityChoice } from '../../../bindings/PriorityChoice'
export type { ObjectiveResult } from '../../../bindings/ObjectiveResult'
export type { ObjectiveState } from '../../../bindings/ObjectiveState'
export type { SignedDecisionInput } from '../../../bindings/SignedDecisionInput'
export type { Session } from '../../../bindings/Session'
export type { DecisionEntry } from '../../../bindings/DecisionEntry'
export type { DecisionLog } from '../../../bindings/DecisionLog'
export type { DecisionOutcome } from '../../../bindings/DecisionOutcome'
export type { DecisionResult } from '../../../bindings/DecisionResult'
export type { DecisionState } from '../../../bindings/DecisionState'
export type { Me } from '../../../bindings/Me'
export type { OrgDefinition } from '../../../bindings/OrgDefinition'
export type { OrgRef } from '../../../bindings/OrgRef'
export type { RefusalCode } from '../../../bindings/RefusalCode'
export type { RootChangeKind } from '../../../bindings/RootChangeKind'
export type { RootChangeRef } from '../../../bindings/RootChangeRef'
export type { StartedRecovery } from '../../../bindings/StartedRecovery'
export type { Person } from '../../../bindings/Person'
export type { ReasonCode } from '../../../bindings/ReasonCode'
export type { SnapshotSource } from '../../../bindings/SnapshotSource'
export type { TeamLocation } from '../../../bindings/TeamLocation'
export type { TeamPlace } from '../../../bindings/TeamPlace'
export type { TeamRef } from '../../../bindings/TeamRef'
export type { TeamSnapshot } from '../../../bindings/TeamSnapshot'
export type { RequestHold } from '../../../bindings/RequestHold'
export type { RequestInTalk } from '../../../bindings/RequestInTalk'

/** One decision: which request it answers (`answerWith` is copied from the request) and what was decided. */
export interface DecisionAnswer {
  org: string
  team: string
  answerWith: AnswerWith
  /** The request's title. The request leaves the team's view once answered, so the node keeps the title in its log. */
  title: string
  choice?: string
  /** What the chosen option says, kept in the decision log because the request is gone from the team's view once answered. */
  choiceLabel?: string
  text: string
}

export type { UnitBudget } from '../../../bindings/UnitBudget'
export type { UnitBudgets } from '../../../bindings/UnitBudgets'
