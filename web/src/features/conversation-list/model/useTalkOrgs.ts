import { useApi } from '@/api/context'
import type { Me } from '@/api/clientApi'
import type { ShownAgent } from '@/api/conversationAnswers'
import { meQuery } from '@/api/queries'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { useOrgChoice, type OrgChoice } from '@/shared/orgChoice'

export interface TalkOrgs {
  /** The orgs of the account: none until the viewer is read, and then there is no org to choose and none to mark. */
  orgs: Me['orgs']
  orgChoice: OrgChoice
  /** The name of the agent's org, only for an account that belongs to more than one (a row says whose team it is then, as an inbox card does). */
  markOf: (agent: Pick<ShownAgent, 'org'>) => string | undefined
}

/** The orgs of the account and the choice of orgs kept for the talk screen. */
export function useTalkOrgs(): TalkOrgs {
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const orgChoice = useOrgChoice(me, 'talk')
  const orgs = me?.orgs ?? [] /* stand-in-ok(routing): the orgs to choose from and to name; until the viewer is read none is drawn and no list is narrowed */
  return {
    orgs,
    orgChoice,
    markOf: (agent) => (orgs.length > 1 ? orgs.find((org) => org.id === agent.org)?.label : undefined),
  }
}
