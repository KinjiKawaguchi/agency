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
const root = partOf<Root, 'delegations' | 'agentDelegations'>({
  delegations: maybe(list(partOf<NonNullable<Root['delegations']>[number], 'unit'>({ unit: text }))),
  agentDelegations: maybe(list(partOf<NonNullable<Root['agentDelegations']>[number], 'unit' | 'agent'>({ unit: text, agent: text }))),
})

// Check what the editor reads and keep the whole signed body, including fields this client does not know.
const definition = partOf<OrgDefinition, 'org' | 'label' | 'version' | 'shape' | 'at' | 'root' | 'departments' | 'teams'
  | 'people' | 'units' | 'agents' | 'retiredAgents' | 'seats' | 'externals'>({
  org: text, label: text, version: count, shape: maybe(count), at: text, root, units: maybe(list(unit)),
  departments: list(partOf<Item<'departments'>, 'id'>({ id: text })),
  teams: list(partOf<Item<'teams'>, 'id'>({ id: text })),
  people: list(partOf<Item<'people'>, 'id' | 'label' | 'kind' | 'unit' | 'formerly'>({ ...placed, kind: maybe(word()), formerly: maybe(list(text)) })),
  agents: maybe(list(partOf<Item<'agents'>, 'id' | 'label' | 'unit'>(placed))),
  retiredAgents: maybe(list(text)),
  seats: maybe(list(partOf<Item<'seats'>, 'id' | 'label' | 'unit'>(placed))),
  externals: maybe(list(partOf<Item<'externals'>, 'id' | 'label'>(named))),
})
const read = checked(reading<DraftBase>(obj<Pick<DraftBase, 'definition' | 'digest'>>({ definition, digest: text }), 'draft base'))

export const draftCalls = ({ get }: Transport) => ({
  draftBase: async (org: string, signal: AbortSignal): Promise<DraftBase> =>
    read(await get<unknown>(at('GET /api/orgs/{org}/draft', { org }), signal)),
})
