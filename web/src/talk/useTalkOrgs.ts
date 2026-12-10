import { useApi } from '../api/context'
import type { Me } from '../api/clientApi'
import type { ShownAgent } from '../api/conversationAnswers'
import { meQuery } from '../api/queries'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { useOrgChoice, type OrgChoice } from '../shared/orgChoice'

export interface TalkOrgs {
  /** The orgs of the account: none until the viewer is read, and then there is no org to choose and none to mark. */
  orgs: Me['orgs']
  orgChoice: OrgChoice
  /** The agents of the orgs the account looks at (chosen on the talk screen, else every org); a viewer not read yet narrows nothing. */
  inShownOrgs: (agents: readonly ShownAgent[]) => readonly ShownAgent[]
  /** The name of the agent's org, only for an account that belongs to more than one (a row says whose team it is then, as an inbox card does). */
  markOf: (agent: Pick<ShownAgent, 'org'>) => string | undefined
}

/** The orgs the talk screen lists agents of: the choice of orgs kept for this screen, applied to the list the node gave for every org of the account. */
export function useTalkOrgs(): TalkOrgs {
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const orgChoice = useOrgChoice(me, 'talk')
  const orgs = me?.orgs ?? [] /* stand-in-ok(routing): the orgs to choose from and to name; until the viewer is read none is drawn and no list is narrowed */
  return {
    orgs,
    orgChoice,
    inShownOrgs: (agents) => (me === undefined ? agents : agents.filter((agent) => orgChoice.shown.includes(agent.org))),
    markOf: (agent) => (orgs.length > 1 ? orgs.find((org) => org.id === agent.org)?.label : undefined),
  }
}
