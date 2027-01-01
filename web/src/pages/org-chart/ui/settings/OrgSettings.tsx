import { useContext, useEffect, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { NodesLine, useNodesBehind } from '@/entities/node/node-behind'
import { useI18n } from '@/i18n'
import '@/i18n/areas/teamSettings'
import { Nothing, Part } from '@/shared/Part'
import { printable } from '@/shared/printable'
import { Editing, SettingsSlot, useSettings } from '../tree/Editable'
import { Field } from './draft/Basics'
import { Value } from './draft/Choice'
import { SettingsHead, SettingsTabs, type SettingsTab } from './draft/SettingsFrame'
import { TeamsBelow } from './draft/TeamsBelow'

interface Props {
  org: string
  chart: OrgChart
  leave: () => void
}

/** Its name and its head. Neither has a change that a client can make: the owner is told so, and what does it. */
function Basics({ org, chart }: Pick<Props, 'org' | 'chart'>) {
  const { t: { teamSettings: words } } = useI18n()
  const isOwner = useContext(Editing)?.roots.includes(org) === true
  const head = chart.members.find((one) => one.id === chart.head)
  const place = chart.units.find((one) => one.id === head?.unit)?.label ?? chart.label
  // The command sets the head of an org written in units, and no other.
  const howHead = chart.shape === 2 ? words.org.head : words.org.name
  return <Part icon="org" title={words.team}>
    <dl className="team-fields">
      <Field title={words.name} {...(isOwner && { about: words.org.name })}>{printable(chart.label)}</Field>
      <Field title={words.lead} {...(isOwner && { about: howHead })}>
        {head ? <Value one={{ id: head.id, label: head.label, kind: head.kind === 'agent' ? 'agent' : 'human', place }} /> : words.unset}
      </Field>
    </dl>
  </Part>
}

/** The teams at the top. The first one that the owner adds begins a draft of the chart, which then has the list (`OrgTeams`). */
function Teams({ org, chart }: Pick<Props, 'org' | 'chart'>) {
  const editing = useSettings(org, chart.shape)
  const forget = useContext(Editing)?.forget
  useEffect(() => () => forget?.(), [org, forget])
  if (editing?.org === org) return <SettingsSlot kind="org" id={org} />
  const add = editing && ((label: string) => {
    editing.choose(org, undefined, label)
    return true
  })
  return <TeamsBelow teams={chart.units.filter((one) => one.parent === undefined)} add={add}
    taken={(label) => chart.units.some((one) => one.label === label)} />
}

function Agents({ chart }: Pick<Props, 'chart'>) {
  const { t: { teamSettings: words } } = useI18n()
  const agents = chart.members.filter((one) => one.kind === 'agent' && one.unit === undefined)
  return <Part title={words.agents} icon="agent">
    {agents.length === 0 ? <Nothing icon="agent">{words.noAgents}</Nothing> :
      <ul className="team-list">{agents.map(({ id, label }) => <li key={id}><Value one={{ id, label, kind: 'agent' }} /></li>)}</ul>}
  </Part>
}

/** Said to the owner while a node has not taken the newest changes; nothing else. */
function NodesBehind({ org }: { org: string }) {
  const nodes = useNodesBehind(org)
  return nodes.length === 0 ? null : <div role="status" className="org-behind"><NodesLine nodes={nodes} /></div>
}

/** The settings of the organization itself, in the shape of a team's, from the chart that every member reads. */
export function OrgSettings({ org, chart, leave }: Props) {
  const { t: { teamSettings: words } } = useI18n()
  const [tab, setTab] = useState<SettingsTab>('basics')
  const title = words.title(printable(chart.label))
  return <article className="team-settings" aria-label={title}>
    <SettingsHead title={title} leave={leave} />
    <SettingsTabs title={title} tab={tab} setTab={setTab} isKept>
      {/* Kept while the agents are shown: the teams' part holds the place of the draft. */}
      <div hidden={tab !== 'basics'}>
        <NodesBehind org={org} />
        <Basics org={org} chart={chart} />
        <Teams org={org} chart={chart} />
      </div>
      {tab === 'agents' && <Agents chart={chart} />}
    </SettingsTabs>
  </article>
}
