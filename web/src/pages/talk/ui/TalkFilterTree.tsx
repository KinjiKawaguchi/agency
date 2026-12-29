import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PickTree, type Branch } from '@/shared/ui/pick-tree'
import type { FilterProps } from '@/features/conversation-list'
import { leavingOut, standOf, taking, treeOf, type Node } from '../model/tree'
import '@/i18n/areas/talk'

/** The units and agents the list can be kept to, any number at once: a unit takes in all under it. Its file's name is its own: a lazy part is weighed by that name, and the inbox has a `FilterTree`. */
export function TalkFilterTree({ agents, orgs, placeOf, chosen, onChange }: FilterProps) {
  const { t } = useI18n()
  const words = t.talk.head
  const top = treeOf(agents, placeOf, orgs)
  const keys = new Set(chosen.map((choice) => choice.key))
  const branchOf = (node: Node, isUnderChosen: boolean): Branch => {
    const stand = isUnderChosen ? 'all' : standOf(node, keys)
    return {
      id: node.key,
      name: node.name,
      above: node.above,
      mark: node.kind === 'agent' ? <WhoFace who={{ name: node.name, kind: 'agent' }} size="xs" /> : <Icon name="org" />,
      isChosen: stand === 'all',
      isPartly: stand === 'some',
      toggle: () => onChange(stand === 'all' ? leavingOut(chosen, top, node) : taking(chosen, node)),
      under: node.under.map((one) => branchOf(one, isUnderChosen || keys.has(node.key))),
    }
  }
  return <PickTree branches={top.map((node) => branchOf(node, false))} label={words.tree} search={words.treeHint} none={words.treeNone} />
}
