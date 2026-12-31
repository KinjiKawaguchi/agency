import type { OrgDefinition } from '@/api/clientApi'
import { entry } from './apply'
import { runningNode } from './settings'
import type { TeamSetting } from './settings'

/** A team must keep the proof its runtime asks for, including the key order. Removing a team also removes its budget. */
export function settingNeedsHardware(before: OrgDefinition, change: TeamSetting): boolean {
  if (change.kind !== 'setTeamNode' && change.kind !== 'deleteEmptyTeam') return false
  const unit = entry(before.units, change.id)
  if (change.kind === 'deleteEmptyTeam' && (unit.weeklyBudgetUsd !== undefined || unit.plan !== undefined)) return true
  const asked = unit.team && runningNode(before, unit.team.node)?.proof
  if (!asked) return false
  const next = change.kind === 'setTeamNode' ? runningNode(before, change.node)?.proof : undefined
  return !next || asked.mode !== next.mode || asked.keys.length !== next.keys.length
    || asked.keys.some((key, index) => key !== next.keys[index])
}
