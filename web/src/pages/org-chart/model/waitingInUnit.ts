import { teamsOfUnit, type UnitTree } from './unitModel'

/** The team's own queue, by subtracting complete child queues from the subtree count the node gives. */
export function waitingInUnit(tree: UnitTree, unit: string): number | undefined {
  const row = tree.units.get(unit)
  if (row?.team === undefined || row.waiting === undefined) return undefined
  let own = row.waiting
  for (const child of tree.childrenOf(unit)) {
    const below = tree.units.get(child)?.waiting
    if (below !== undefined) own -= below
    else if (teamsOfUnit(tree, child).length > 0) return undefined
  }
  return own >= 0 ? own : undefined
}
