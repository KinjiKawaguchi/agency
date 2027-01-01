// The org's definition (`GET /api/orgs/{org}`). Of it the screens read whose account is whose id, the teams' plans (what a team is meant to spend, against what it spent; the aims of a project), the KPIs the
// definition lists and the names of its people, its seats and its external parties; the rest is signed text for the node and for the apps that check signatures, which the page does not read. It is read
// once, here, so that no screen indexes into a list that is not one. A plan's shares are checked where they are used (`evaluation/effort.ts`), which shows a plan that does not add up as no plan stated.
import type { Aim } from '../../../bindings/Aim'
import type { TeamPlan } from '../../../bindings/TeamPlan'
import type { OrgDefinition } from './clientApi'
import { anything, count, list, maybe, obj, partOf, reading, text } from './shape'

type Of<T> = T extends Array<infer Item> ? Item : never

const aim = obj<Aim>({ epic: text, kpi: text })

const plan = obj<TeamPlan>({ allocation: anything(), weeklyBudgetUsd: count, aims: maybe(list(aim)) })

const definitionShape = obj<Pick<OrgDefinition, 'people' | 'teams' | 'kpis' | 'seats' | 'externals'>>({
  people: list(partOf<Of<OrgDefinition['people']>, 'id' | 'account' | 'label'>({ id: text, account: text, label: text })),
  teams: list(partOf<Of<OrgDefinition['teams']>, 'id' | 'plan'>({ id: text, plan: maybe(plan) })),
  kpis: maybe(list(partOf<Of<NonNullable<OrgDefinition['kpis']>>, 'id'>({ id: text }))),
  seats: maybe(list(partOf<Of<NonNullable<OrgDefinition['seats']>>, 'id' | 'label'>({ id: text, label: text }))),
  externals: maybe(list(partOf<Of<NonNullable<OrgDefinition['externals']>>, 'id' | 'label'>({ id: text, label: text }))),
})

export const readOrgDefinition = reading<OrgDefinition>(definitionShape, 'org definition')
