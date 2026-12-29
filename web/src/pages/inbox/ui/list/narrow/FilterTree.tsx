import '@/i18n/areas/inboxPage'
import type { Me, OrgRef } from '@/api/clientApi'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Checkbox } from '@/shared/ui/checkbox'
import { selectionFor, standOf } from '@/shared/lib/treeSelection'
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

interface Choice { key: string; from?: From }
interface Node extends Choice { name: string; who?: Raiser; under: readonly Node[] }
const { taking, leavingOut } = selectionFor<Choice, Node>(({ key, from }) => from ? { key, from } : { key })
const person = ({ org, team, name }: From): Choice => ({ key: JSON.stringify([org, team, name]), from: { org, team, name } })

function branches({ me, raisers, conditions, onChange }: FilterTreeProps): readonly Branch[] {
  const teamsOf = (org: OrgRef): Node[] => org.teams.map((team) => ({
    key: `${org.id}/${team.id}`,
    name: team.label,
    under: raisers.filter((one) => one.org === org.id && one.team === team.id)
      .map((who) => ({ ...person(who), name: who.name, who, under: [] })),
  }))
  const roots = me.orgs.map((org) => ({ key: org.id, name: org.label, under: teamsOf(org) }))
  const choices = [...conditions.places.map((key) => ({ key })), ...conditions.froms.map(person)]
  const keys = new Set(choices.map((choice) => choice.key))
  const change = (next: readonly Choice[]) => onChange({
    ...conditions,
    places: next.flatMap((choice) => choice.from ? [] : [choice.key]),
    froms: next.flatMap((choice) => choice.from ? [choice.from] : []),
  })
  const line = (node: Node, covered: boolean): Branch => {
    const stand = covered ? 'all' : standOf(node, keys)
    return {
      id: node.key, name: node.name,
      mark: node.who ? <WhoFace who={node.who} size="xs" /> : <Icon name="org" />,
      isChosen: stand === 'all', isPartly: stand === 'some',
      toggle: () => change(stand === 'all' ? leavingOut(choices, roots, node) : taking(choices, node)),
      under: node.under.map((child) => line(child, covered || keys.has(node.key))),
    }
  }
  const all = roots.map((root) => line(root, false))
  return all.length === 1 ? all.flatMap((root) => root.under) : all
}

export function FilterTree(props: FilterTreeProps) {
  const { conditions, onChange } = props
  const { t } = useI18n()
  const text = t.inboxPage.filters
  return (
    <>
      <label className="pick-row pick-others">
        <Checkbox checked={conditions.hasOthers} onChange={() => onChange({ ...conditions, hasOthers: !conditions.hasOthers })} />
        <span className="pick-name">{text.withOthers}</span>
      </label>
      <PickTree branches={branches(props)} label={text.tree} search={text.seek} none={text.nothingFound} />
    </>
  )
}
