import type { DraftApproval } from '../../../../bindings/DraftApproval'
import type { DraftApprovalTerms } from '../../../../bindings/DraftApprovalTerms'
import type { DraftApproved } from '../../../../bindings/DraftApproved'
import type { DraftAsked } from '../../../../bindings/DraftAsked'
import type { DraftPresence } from '../../../../bindings/DraftPresence'
import type { DraftBase } from '../../../../bindings/DraftBase'
import type { OrgDefinition } from '../clientApi'
import { at } from '../routes'
import { count, dict, list, maybe, obj, partOf, reading, text, word } from '../shape'
import { checked, type Transport } from './transport'

type Item<K extends keyof OrgDefinition> = NonNullable<OrgDefinition[K]> extends Array<infer Entry> ? Entry : never
type Unit = Item<'units'>
type Team = NonNullable<Unit['team']>
type Root = OrgDefinition['root']

const named = { id: text, label: text }
const placed = { ...named, unit: maybe(text) }
const team = partOf<Team, 'node' | 'talk' | 'owner' | 'participants'>({
  node: text, owner: maybe(text), participants: maybe(dict(text)),
  talk: maybe(obj<NonNullable<Team['talk']>>({ custody: list(word()) })),
})
const unit = partOf<Unit, 'id' | 'label' | 'parent' | 'head' | 'plan' | 'weeklyBudgetUsd' | 'team'>({
  ...named, parent: maybe(text), head: maybe(text), team: maybe(team), weeklyBudgetUsd: maybe(count),
  plan: maybe(partOf<NonNullable<Unit['plan']>, 'weeklyBudgetUsd'>({ weeklyBudgetUsd: count })),
})
const root = partOf<Root, 'account' | 'publicKey' | 'delegations' | 'agentDelegations'>({
  account: text, publicKey: text,
  delegations: maybe(list(partOf<NonNullable<Root['delegations']>[number], 'unit' | 'account' | 'units' | 'agents'>({
    unit: text, account: text, units: count, agents: count,
  }))),
  agentDelegations: maybe(list(partOf<NonNullable<Root['agentDelegations']>[number], 'unit' | 'agent' | 'under' | 'units' | 'weeklyBudgetCeilingUsd' | 'until'>({
    unit: text, agent: text, under: maybe(text), units: list(text), weeklyBudgetCeilingUsd: count, until: maybe(text),
  }))),
})

// Check what the editor reads and keep the whole signed body, including fields this client does not know.
const definition = partOf<OrgDefinition, 'org' | 'label' | 'version' | 'shape' | 'at' | 'root' | 'departments' | 'teams'
  | 'people' | 'units' | 'agents' | 'retiredAgents' | 'seats' | 'externals' | 'nodes'>({
  org: text, label: text, version: count, shape: maybe(count), at: text, root, units: maybe(list(unit)),
  departments: list(partOf<Item<'departments'>, 'id'>({ id: text })),
  teams: list(partOf<Item<'teams'>, 'id'>({ id: text })),
  people: list(partOf<Item<'people'>, 'id' | 'label' | 'kind' | 'unit' | 'formerly' | 'account'>({ ...placed, account: text, kind: maybe(word()), formerly: maybe(list(text)) })),
  agents: maybe(list(partOf<Item<'agents'>, 'id' | 'label' | 'unit' | 'job' | 'brief' | 'runsOn'>({
    ...placed, job: maybe(text), brief: maybe(text),
    runsOn: maybe(obj<NonNullable<Item<'agents'>['runsOn']>>({ product: text, model: maybe(text), effort: maybe(text) })),
  }))),
  nodes: maybe(list(partOf<Item<'nodes'>, 'label' | 'origin'>({ label: text, origin: text }))),
  retiredAgents: maybe(list(text)),
  seats: maybe(list(partOf<Item<'seats'>, 'id' | 'label' | 'unit'>(placed))),
  externals: maybe(list(partOf<Item<'externals'>, 'id' | 'label'>(named))),
})

const presence = maybe(obj<DraftPresence>({ machine: text, prompt: maybe(word()), askAgainAt: maybe(text) }))
const read = checked(reading<DraftBase>(obj<DraftBase>({ definition, digest: text, presence }), 'draft base'))
const terms = checked(reading<DraftApprovalTerms>(obj<DraftApprovalTerms>({
  org: text, root: text, account: text, after: count, afterDigest: text, draft: text, words: list(text), custody: word(), presence,
}), 'draft terms'))
const asked = checked(reading<DraftAsked>(obj<DraftAsked>({
  org: text, once: text, state: word(), code: text, machine: text, version: maybe(count), message: maybe(text), askAgainAt: maybe(text),
}), 'draft prompt'))
const approved = checked(reading<DraftApproved>(obj<DraftApproved>({ org: text, version: count }), 'approved draft'))
const screen = (canWait: boolean) => ({ presence: canWait ? 'screen' : undefined })

export const draftCalls = ({ get, post }: Transport) => ({
  draftBase: async (org: string, signal: AbortSignal, canWait = false): Promise<DraftBase> =>
    read(await get<unknown>(at('GET /api/orgs/{org}/draft', { org }, screen(canWait)), signal)),
  draftTerms: async (org: string, body: OrgDefinition, canWait: boolean): Promise<DraftApprovalTerms> =>
    terms(await post<unknown>(at('POST /api/orgs/{org}/draft', { org }, screen(canWait)), body)),
  approveDraft: async (org: string, body: DraftApproval, canWait: boolean): Promise<DraftApproved | DraftAsked> => {
    const result = await post<unknown>(at('POST /api/orgs/{org}/draft/approve', { org }, screen(canWait)), body)
    return result && typeof result === 'object' && 'state' in result ? asked(result) : approved(result)
  },
  draftAsked: async (org: string, once: string, signal: AbortSignal): Promise<DraftAsked> =>
    asked(await get<unknown>(at('GET /api/orgs/{org}/draft/asked/{once}', { org, once }), signal)),
})
