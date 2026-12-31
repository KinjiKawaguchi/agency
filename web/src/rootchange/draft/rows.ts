import type { OrgDefinition } from '@/api/clientApi'
import type { Messages } from '@/i18n/en'
import { catalogOf } from '@/i18n/registry'
import '@/i18n/areas/orgDraft'
import { printable } from '@/shared/printable'
import type { ParticipantChange } from './participants'
import { entry } from './apply'
import { settingSentence } from './settingRows'
import type { DraftRow, OrgChange } from './change'

const named = (item: { id: string; label: string }): string => `${printable(item.label)} (${item.id})`

function sentence(t: Messages['orgDraft'], org: OrgDefinition, edit: OrgChange): string {
  const unit = (id?: string) => id === undefined ? printable(org.label) : named(entry(org.units, id))
  const member = (id: string) => named(org.people.find((one) => one.id === id) ?? entry(org.agents, id))
  switch (edit.kind) {
    case 'setAgentJob': {
      const agent = entry(org.agents, edit.id)
      return t.job(named(agent), agent.job === undefined ? undefined : printable(agent.job), edit.job)
    }
    case 'renameTeam':
    case 'setTeamNode':
    case 'removeBrowserAccess':
    case 'endDelegation':
    case 'deleteEmptyTeam': return settingSentence(t, org, edit, named)
    case 'addTeam': return t.team(named(edit), unit(edit.parent))
    case 'addAgent': return t.agent(named(edit), unit(edit.unit), edit.job)
    case 'addSeat': return t.seat(named(edit), unit(edit.unit))
    case 'renameSeat': return t.rename(named(entry(org.seats, edit.id)), edit.label)
    case 'setHead': {
      const previous = entry(org.units, edit.id).head
      return t.head(unit(edit.id), member(edit.head), previous === undefined ? undefined : member(previous))
    }
    case 'moveTeam': return t.move(unit(edit.id), unit(edit.parent), unit(entry(org.units, edit.id).parent))
    case 'moveAgent': {
      const agent = entry(org.agents, edit.id)
      return t.move(named(agent), unit(edit.unit), agent.unit === undefined ? undefined : unit(agent.unit))
    }
    case 'takeOut': {
      const agent = entry(org.agents, edit.id)
      if (agent.unit === undefined) throw new Error('Agent is already outside a team')
      return t.out(named(agent), unit(agent.unit))
    }
  }
}

const marks: Record<OrgChange['kind'], DraftRow['mark']> = {
  setAgentJob: 'changed',
  addTeam: 'added', addAgent: 'added', addSeat: 'added', renameSeat: 'changed', setHead: 'changed',
  moveTeam: 'moved', moveAgent: 'moved', takeOut: 'crossedOut',
  renameTeam: 'changed', setTeamNode: 'changed', removeBrowserAccess: 'changed',
  endDelegation: 'crossedOut', deleteEmptyTeam: 'crossedOut',
}

export function row(org: OrgDefinition, change: OrgChange, needsHardware: boolean, participants: readonly ParticipantChange[]): DraftRow {
  const describe = (t: Messages['orgDraft']) => printable([
    sentence(t, org, change),
    ...participants.map(({ kind, team, name, id }) => t[kind](named(team), name, id)),
  ].join(' '))
  return {
    change, mark: marks[change.kind], needsHardware,
    en: describe(catalogOf('en').orgDraft),
    ja: describe(catalogOf('ja').orgDraft),
  }
}
