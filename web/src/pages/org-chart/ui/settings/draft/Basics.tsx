import { useId, type ReactNode } from 'react'
import { above } from '@/rootchange/draft/apply'
import { entriesOf } from '@/rootchange/draft/change'
import { runningNode, runningNodes } from '@/rootchange/draft/settings'
import { Part } from '@/shared/Part'
import { PartAbout } from '@/shared/PartAbout'
import { printable } from '@/shared/printable'
import { PlainInput } from '@/shared/ui/plain-input'
import { Changed, Pick, Value, type Choice } from './Choice'
import { validName } from './inputs'
import type { Editor, Unit } from './useTeamDraft'

export type Panel = { editor: Editor; unit: Unit }

function Field({ title, about, children }: { title: string; about?: string; children: ReactNode }) {
  return <div>
    <dt>{title}{about && <PartAbout title={title}>{about}</PartAbout>}</dt>
    <dd>{children}</dd>
  </div>
}

function Name({ editor, unit }: Panel) {
  const { name, setName, put, previous, words } = editor
  const id = useId()
  const invalid = name !== undefined && !validName(name)
  const change = (value: string) => {
    const label = value.trim()
    setName(value === previous?.label ? undefined : value)
    if (validName(value)) put({ kind: 'renameTeam', id: unit.id, label }, label === previous?.label)
  }
  return <div>
    <dt><label htmlFor={id}>{words.name}</label></dt>
    <dd className="team-name">
      <div className="team-name-field">
        <PlainInput id={id} value={name ?? printable(unit.label)} onChange={(event) => change(event.target.value)}
          aria-invalid={invalid} onBlur={() => { if (!invalid) setName(undefined) }} />
        {previous && previous.label !== unit.label && <Changed />}
      </div>
      {invalid && <span role="alert">{words.invalid}</span>}
    </dd>
  </div>
}

function Runtime({ editor, unit }: Panel) {
  const { org, base, previous, words, put } = editor
  const { id, team } = unit
  if (!team) return null
  const owner = org.people.find((one) => one.id === team.owner)
  const place = org.units?.find((one) => one.id === owner?.unit)?.label ?? org.label
  const node = (id: string): Choice => ({ kind: 'node', id, label: runningNode(org, id)?.label ?? id })
  const both = team.talk?.custody.includes('browser')
  return <>
    <Field title={words.node}>
      <Pick title={words.node} selected={team.node} options={runningNodes(base.definition).map(node)}
        choose={({ id: node }) => put({ kind: 'setTeamNode', id, node }, node === previous?.team?.node)}>
        <Value one={node(team.node)} />
      </Pick>
      {team.node !== previous?.team?.node && <Changed />}
    </Field>
    <Field title={words.requests} about={words.requestsAbout + ' ' + words.appRequired}>
      {owner ? <Value one={{ ...owner, kind: 'human', place }} /> : words.local}
    </Field>
    <Field title={words.senders} about={both ? words.talkAbout : words.appRequired}>
      {both ? <Pick title={words.senders} selected="both" options={[{ id: 'apps', label: words.apps }, { id: 'both', label: words.both }]}
        choose={(one) => { if (one.id === 'apps') put({ kind: 'removeBrowserAccess', id }) }}>{words.both}</Pick>
        : <span>{words.apps}</span>}
      {!both && previous?.team?.talk?.custody.includes('browser') && <Changed />}
    </Field>
  </>
}

export function Basics({ editor, unit }: Panel) {
  const { id, head, parent } = unit
  const { org, words, put, previous } = editor
  const units = entriesOf(org.units)
  const top: Choice = { id: '', kind: 'team', label: org.label }
  const parents = [top, ...units.filter((one) => !above(org, one.id).some((ancestor) => ancestor.id === id))
    .map((one): Choice => ({ id: one.id, kind: 'team', label: one.label }))]
  const person = (one: { id: string; label: string; unit?: string }, kind: Choice['kind']): Choice => ({
    id: one.id, label: one.label, kind, unit: one.unit,
    place: editor.base.definition.units?.find((team) => team.id === one.unit)?.label ?? units.find((team) => team.id === one.unit)?.label ?? org.label,
  })
  const people = [
    ...org.people.filter((one) => one.kind !== 'node').map((one) => person(one, 'human')),
    ...entriesOf(org.agents).map((one) => person(one, 'agent')),
  ]
  const lead = people.find((one) => one.id === head)
  return <Part icon="org" title={words.team}>
    <dl className="team-fields">
      <Name editor={editor} unit={unit} />
      <Field title={words.lead}>
        <Pick title={words.lead} options={people} units={units} search selected={head}
          choose={(one) => put({ kind: 'setHead', id, head: one.id }, previous?.head === one.id)}>
          {lead ? <Value one={lead} /> : words.unset}
        </Pick>
        {head !== previous?.head && <Changed />}
      </Field>
      <Field title={words.parent} about={words.parentAbout}>
        <Pick title={words.parent} options={parents} units={units} search selected={parent ?? top.id}
          choose={(one) => put({ kind: 'moveTeam', id, ...(one.id ? { parent: one.id } : {}) }, (previous?.parent ?? top.id) === one.id)}>
          <Value one={parents.find((one) => one.id === parent) ?? top} />
        </Pick>
        {parent !== previous?.parent && <Changed />}
      </Field>
      <Runtime editor={editor} unit={unit} />
    </dl>
  </Part>
}
