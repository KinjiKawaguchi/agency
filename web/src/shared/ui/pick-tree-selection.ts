interface Choice {
  key: string
}

interface Node extends Choice {
  under: readonly Node[]
}

const keysUnder = (node: Node): readonly string[] => [node.key, ...node.under.flatMap(keysUnder)]

export type Stand = 'all' | 'some' | 'none'

/** How much of a line the choices take in: all of it where it is chosen itself or all under it is. */
export function standOf(node: Node, chosen: ReadonlySet<string>): Stand {
  if (chosen.has(node.key)) return 'all'
  const stands = node.under.map((one) => standOf(one, chosen))
  if (stands.every((one) => one === 'none')) return 'none'
  return stands.every((one) => one === 'all') ? 'all' : 'some'
}

export function selectionFor<C extends Choice, N extends C & { under: readonly N[] }>(choiceOf: (node: N) => C) {
  const without = (chosen: readonly C[], node: N): readonly C[] => {
    const keys = new Set(keysUnder(node))
    return chosen.filter((choice) => !keys.has(choice.key))
  }

  const taking = (chosen: readonly C[], node: N): readonly C[] => [...without(chosen, node), choiceOf(node)]

  /** To clear a child of a selected branch, replace the branch with its children before descending. */
  function leavingOut(chosen: readonly C[], top: readonly N[], node: N): readonly C[] {
    const holding = top.find((one) => keysUnder(one).includes(node.key))
    if (holding === undefined) return chosen
    if (holding.key === node.key) return without(chosen, node)
    const isWhole = chosen.some((choice) => choice.key === holding.key)
    const opened = isWhole ? [...without(chosen, holding), ...holding.under.map(choiceOf)] : chosen
    return leavingOut(opened, holding.under, node)
  }

  return { taking, leavingOut }
}
