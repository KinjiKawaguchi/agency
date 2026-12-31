import type { OrgDefinition } from '@/api/clientApi'
import { catalogOf } from '@/i18n/registry'
import { printable } from '@/shared/printable'
import type { DraftRow, OrgChange } from '../draft'
import '@/i18n/areas/orgDraft'

type Team = NonNullable<OrgDefinition['units']>[number]
type End = Extract<OrgChange, { kind: 'endDelegation' }>
type Words = ReturnType<typeof catalogOf>['orgDraft']
const name = (one: { label: string; id: string }) => `${printable(one.label)} (${one.id})`

function one<T>(list: readonly T[] | undefined, matches: (item: T) => boolean): T {
  const found = list?.filter(matches)
  if (found?.length !== 1) throw new Error('Expected one entry')
  return found[0]!
}

/** Each delegation names a team and a particular kind of recipient. Nothing else in root is covered. */
function end(org: OrgDefinition, edit: End) {
  const { root } = org
  if ('agent' in edit) {
    if ('account' in edit || root.agentDelegations?.some(d => d.under === edit.id)) throw new Error('Ambiguous or dependent delegation')
    const { agentDelegations: list, ...rest } = root
    const target = one(list, d => d.unit === edit.id && d.agent === edit.agent)
    const left = list!.filter(d => d !== target)
    const who = name(one(org.agents, agent => agent.id === edit.agent))
    return { who, root: left.length ? { ...rest, agentDelegations: left } : rest }
  }
  const { delegations: list, ...rest } = root
  const target = one(list, d => d.unit === edit.id && d.account === edit.account)
  const left = list!.filter(d => d !== target)
  const person = org.people.find(member => member.account === edit.account)
  return { who: person ? name(person) : printable(edit.account), root: left.length ? { ...rest, delegations: left } : rest }
}

/** Check both languages and the mark against only the fields this sentence can describe. */
function check(detail: DraftRow, say: (words: Words) => string, mark: DraftRow['mark'] = 'changed') {
  if (detail.mark !== mark || detail.ja !== printable(say(catalogOf('ja').orgDraft)) || detail.en !== printable(say(catalogOf('en').orgDraft))) {
    throw new Error('Undescribed setting')
  }
}

function deleted(org: OrgDefinition, team: Team): OrgDefinition {
  const { units, ...rest } = org
  const id = team.id
  if (units?.some(item => item.parent === id) || org.people.some(item => item.unit === id)
    || org.agents?.some(item => item.unit === id) || org.seats?.some(item => item.unit === id)
    || (team.team?.participants && Object.keys(team.team.participants).length)
    || org.root.delegations?.some(d => d.unit === id)
    || org.root.agentDelegations?.some(d => d.unit === id || d.units.includes(id))) throw new Error('Team is not empty')
  const left = units!.filter(item => item !== team)
  return left.length ? { ...rest, units: left } : rest
}

/** Reconstruct a setting without using any draft transformation. Other edits must pass the chart's own description. */
export function describedSetting(base: OrgDefinition, org: OrgDefinition, detail: DraftRow): OrgDefinition | undefined {
  const edit = detail.change
  const unit = () => one(org.units, team => team.id === edit.id)
  const replace = (next: Team) => ({ ...org, units: org.units?.map(item => item.id === edit.id ? next : item) })
  switch (edit.kind) {
    case 'renameTeam': {
      const team = unit()
      check(detail, t => t.renameTeam(name(team), edit.label))
      return replace({ ...team, label: edit.label })
    }
    case 'setTeamNode': {
      const team = unit()
      const runtime = team.team
      if (!runtime || !base.units?.some(item => item.team?.node === edit.node)) throw new Error('Unknown running node')
      check(detail, t => t.node(name(team), runtime.node, edit.node))
      return replace({ ...team, team: { ...runtime, node: edit.node } })
    }
    case 'removeBrowserAccess': {
      const team = unit()
      const runtime = team.team
      if (!runtime?.talk?.custody.includes('browser')) throw new Error('No browser access')
      check(detail, t => t.apps(name(team)))
      return replace({ ...team, team: { ...runtime, talk: { ...runtime.talk, custody: ['hardware'] } } })
    }
    case 'endDelegation': {
      const { who, root } = end(org, edit)
      check(detail, t => t.end(name(unit()), who), 'crossedOut')
      return { ...org, root }
    }
    case 'deleteEmptyTeam': {
      const team = unit()
      check(detail, t => t.deleteTeam(name(team)), 'crossedOut')
      return deleted(org, team)
    }
    case 'setAgentJob': {
      const agent = one(org.agents, item => item.id === edit.id)
      const { job, ...rest } = agent
      check(detail, t => t.job(name(agent), job === undefined ? undefined : printable(job), edit.job))
      const after = edit.job === undefined ? rest : { ...rest, job: edit.job }
      return { ...org, agents: org.agents?.map(item => item === agent ? after : item) }
    }
  }
}
