import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { entriesOf } from '@/rootchange/draft/change'
import { canDeleteTeam } from '@/rootchange/draft/settings'
import { Part, Nothing } from '@/shared/Part'
import { PartAbout } from '@/shared/PartAbout'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { Changed, Pick, Value, type Choice } from './Choice'
import type { Panel } from './Basics'

export function Delegations({ editor, unit }: Panel) {
  const { base, org, changes, put, words, undo, onMember } = editor
  const { fmt } = useI18n()
  const { id } = unit
  const { root, units } = base.definition
  const all = [...entriesOf(root.delegations), ...entriesOf(root.agentDelegations)].filter((one) => one.unit === id)
  return <Part title={words.delegates} icon="shield" about={words.delegatesAbout}
    className="team-delegates" beside={<Icon name="check" />}>
    {all.length === 0 ? <Nothing icon="shield">{words.none}</Nothing> :
      <ul className="team-list">{all.map((one) => {
        const who = 'agent' in one ? org.agents?.find((agent) => agent.id === one.agent)
          : org.people.find((person) => person.account === one.account)
        const key = 'agent' in one ? one.agent : one.account
        const name = printable(who?.label ?? key)
        const place = units?.find((one) => one.id === who?.unit)?.label
          ?? org.units?.find((one) => one.id === who?.unit)?.label ?? org.label
        const index = changes.findIndex((edit) => edit.kind === 'endDelegation' && edit.id === id && (
          'agent' in one ? 'agent' in edit && one.agent === edit.agent : 'account' in edit && edit.account === one.account))
        const limits = 'agent' in one ? words.limits(fmt.money(one.weeklyBudgetCeilingUsd), one.until && fmt.dayWithYear(one.until))
          : words.delegated(one.units, one.agents)
        const end = () => put({ kind: 'endDelegation', id, ...('agent' in one ? { agent: key } : { account: key }) })
        const holder = ('agent' in one ? 'agent-' : 'account-') + key
        const value = <>
            <Value one={{ id: key, label: name, kind: 'agent' in one ? 'agent' : 'human', place }} />
            <small>{limits}</small>
        </>
        return <li key={holder} data-removed={index >= 0 || undefined}>
          {who && onMember ? <PlainButton look="bare" className="team-holder" onClick={() => onMember(who.id, who.unit)}>{value}</PlainButton>
            : <div className="team-holder">{value}</div>}
          {index >= 0 ? <><Changed /><IconButton icon="back" label={words.putBack(name)} onClick={() => undo(index)} /></>
            : <IconButton icon="close" label={words.end(name)} onClick={end} />}
        </li>
      })}</ul>}
  </Part>
}

export function Subteams({ editor, unit }: Panel) {
  const { org, words, put, idFor, changes, undo } = editor
  const units = entriesOf(org.units)
  const below = units.filter((one) => one.parent === unit.id)
  const add = <Pick title={words.addTeam} options={[]} create="team" taken={(label) => units.some((one) => one.label === label)}
    add={(label) => put({ kind: 'addTeam', id: idFor('team', label), label, parent: unit.id })} />
  const empty = canDeleteTeam(org, unit.id)
  return <>
    <Part title={words.below} icon="org-chart" end={add}>
      {below.length === 0 ? <Nothing icon="org-chart">{words.noTeams}</Nothing> :
        <ul className="team-list">{below.map((one) => {
          const index = changes.findIndex((edit) => edit.kind === 'addTeam' && edit.id === one.id)
          const name = printable(one.label)
          return <li key={one.id}>
            <span>{name}</span>
            {index >= 0 && <><Changed /><IconButton icon="close" label={words.undoAdd(name)} onClick={() => undo(index)} /></>}
          </li>
        })}</ul>}
    </Part>
    <div className="team-remove">
      <PlainButton look="primary" disabled={!empty} onClick={() => put({ kind: 'deleteEmptyTeam', id: unit.id })}>{words.remove}</PlainButton>
      {!empty && <PartAbout title={words.cannotDelete}>{words.notEmpty}</PartAbout>}
    </div>
  </>
}

export function Agents({ editor, unit }: Panel) {
  const { words, org, put, idFor, changes, undo, base } = editor
  const agents = entriesOf(org.agents)
  const takenOut = (id: string) => base.definition.agents?.some((one) => one.id === id && one.unit === unit.id)
    && changes.some((edit) => edit.kind === 'takeOut' && edit.id === id)
  const here = agents.filter((one) => one.unit === unit.id || takenOut(one.id))
  const options = agents.filter((one) => !here.includes(one)).map((one): Choice => ({
    ...one, kind: 'agent', place: org.units?.find((team) => team.id === one.unit)?.label,
  }))
  const add = <Pick title={words.addAgent} options={options} units={entriesOf(org.units)} create="agent" taken={(label) => here.some((one) => one.label === label)}
    choose={(one) => put({ kind: 'moveAgent', id: one.id, unit: unit.id })}
    add={(label) => put({ kind: 'addAgent', id: idFor('agent', label), label, unit: unit.id })} />
  return <Part title={words.agents} icon="agent" about={words.agentsAbout} end={add}>
    {here.length === 0 ? <Nothing icon="agent">{words.noAgents}</Nothing> :
      <ul className="team-list">{here.map((one) => {
        const { id } = one
        const name = printable(one.label)
        const removed = takenOut(id)
        const index = changes.findLastIndex((edit) => edit.id === id &&
          (edit.kind === 'takeOut' || edit.kind === 'addAgent' || edit.kind === 'moveAgent'))
        const source = base.definition.agents?.find((agent) => agent.id === id)?.unit
        const place = source !== unit.id ? org.units?.find((team) => team.id === source)?.label : undefined
        return <li key={id} data-removed={removed || undefined}>
          <Value one={{ ...one, kind: 'agent', place }} />
          {index >= 0 ? <><Changed /><IconButton icon="back" label={removed ? words.putBack(name) : words.undoAdd(name)} onClick={() => undo(index)} /></>
            : <IconButton icon="close" label={words.takeOut(name)} onClick={() => put({ kind: 'takeOut', id })} />}
        </li>
      })}</ul>}
  </Part>
}
