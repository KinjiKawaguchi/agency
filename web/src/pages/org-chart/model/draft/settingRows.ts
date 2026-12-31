import type { OrgDefinition } from '@/api/clientApi'
import type { Messages } from '@/i18n/en'
import { printable } from '@/shared/printable'
import { entry } from './apply'
import type { TeamSetting } from './settings'

export function settingSentence(t: Messages['orgDraft'], org: OrgDefinition, edit: TeamSetting, named: (item: { id: string; label: string }) => string): string {
  const unit = entry(org.units, edit.id)
  const title = named(unit)
  switch (edit.kind) {
    case 'renameTeam': return t.renameTeam(title, edit.label)
    case 'setTeamNode': {
      if (!unit.team) throw new Error('Expected a team with a runtime')
      return t.node(title, unit.team.node, edit.node)
    }
    case 'removeBrowserAccess': return t.apps(title)
    case 'endDelegation': {
      if ('agent' in edit) return t.end(title, named(entry(org.agents, edit.agent)))
      const person = org.people.find((one) => one.account === edit.account)
      return t.end(title, person ? named(person) : printable(edit.account))
    }
    case 'deleteEmptyTeam': return t.deleteTeam(title)
  }
}
