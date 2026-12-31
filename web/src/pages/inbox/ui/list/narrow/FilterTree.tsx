import '@/i18n/areas/inboxPage'
import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import type { Me, OrgChart, OrgRef } from '@/api/clientApi'
import { unitsAbove } from '@/api/chartWay'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Checkbox } from '@/shared/ui/checkbox'
import { selectionFor, standOf } from '@/shared/ui/pick-tree-selection'
import type { Conditions, From } from '../../../model/conditions'
import type { Raiser } from './people'
import { PickTree, type Branch } from '@/shared/ui/pick-tree'
import './pick.css'

interface FilterTreeProps {
  me: Me
  raisers: readonly Raiser[]
  conditions: Conditions
  onChange: (next: Conditions) => void
}

interface Choice { key: string; raiser?: From; teams?: readonly string[] }
interface Node extends Choice { name: string; who?: Raiser; isDirectTeam?: boolean; under: readonly Node[] }
interface TeamNode extends Node { teams: readonly string[] }
const { taking, leavingOut } = selectionFor<Choice, Node>((node) => node)
const person = ({ org, team, name }: From): Choice => ({ key: JSON.stringify([org, team, name]), raiser: { org, team, name } })

/** Only teams of the viewer can be selected. Where the chart is incomplete, keep each team at the nearest known parent or the top. */
function teamsOf(org: OrgRef, raisers: readonly Raiser[], client: QueryClient): Node[] {
  const chart = client.getQueryData<OrgChart>(['org-chart', org.id])
  const known = new Set(org.teams.map((team) => team.id))
  const teams = org.teams.map((team) => ({
    ...team,
    parent: chart === undefined ? undefined : unitsAbove(chart, team.id)?.findLast((unit) => known.has(unit.id))?.id,
  }))
  const below = (parent?: string): TeamNode[] => teams.filter((team) => team.parent === parent).map((team) => {
    const key = `${org.id}/${team.id}`
    const children = below(team.id)
    const people = raisers.filter((one) => one.org === org.id && one.team === team.id)
      .map((who) => ({ ...person(who), name: who.name, who, under: [] }))
    // A team's own requests are independent of the teams below it. Keep the direct
    // choice in the selection tree without adding a second row for the same team.
    const direct: Node = { key, name: team.label, isDirectTeam: true, under: people }
    return {
      key: JSON.stringify([org.id, team.id]), name: team.label, teams: [key, ...children.flatMap((one) => one.teams)],
      under: [direct, ...children],
    }
  })
  return below()
}

function branches({ me, raisers, conditions, onChange }: FilterTreeProps, client: QueryClient): readonly Branch[] {
  const roots = me.orgs.map((org) => ({ key: org.id, name: org.label, under: teamsOf(org, raisers, client) }))
  const choices = [...conditions.places.map((key) => ({ key })), ...conditions.froms.map(person)]
  const keys = new Set(choices.map((choice) => choice.key))
  const change = (next: readonly Choice[]) => onChange({
    ...conditions,
    places: next.flatMap((choice) => choice.raiser ? [] : choice.teams ?? [choice.key]),
    froms: next.flatMap((choice) => choice.raiser ? [choice.raiser] : []),
  })
  const line = (node: Node, covered: boolean): Branch => {
    const stand = covered ? 'all' : standOf(node, keys)
    const coversChildren = covered || keys.has(node.key)
    return {
      id: node.key, name: node.name,
      mark: node.who ? <WhoFace who={node.who} size="xs" /> : <Icon name="org" />,
      isChosen: stand === 'all', isPartly: stand === 'some',
      toggle: () => change(stand === 'all' ? leavingOut(choices, roots, node) : taking(choices, node)),
      under: node.under.flatMap((child) => child.isDirectTeam
        ? child.under.map((who) => line(who, coversChildren || keys.has(child.key)))
        : [line(child, coversChildren)]),
    }
  }
  const all = roots.map((root) => line(root, false))
  return all.length === 1 ? all.flatMap((root) => root.under) : all
}

export function FilterTree(props: FilterTreeProps) {
  const client = useQueryClient()
  const { conditions, onChange } = props
  const { t } = useI18n()
  const text = t.inboxPage.filters
  return (
    <>
      <label className="pick-row pick-others">
        <Checkbox checked={conditions.hasOthers} onChange={() => onChange({ ...conditions, hasOthers: !conditions.hasOthers })} />
        <span className="pick-name">{text.withOthers}</span>
      </label>
      <PickTree branches={branches(props, client)} label={text.tree} search={text.seek} none={text.nothingFound} />
    </>
  )
}
