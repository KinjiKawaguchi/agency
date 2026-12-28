/**
 * The lines that go on past each row of a tree drawn as a flat list, from the depth of each row: the levels, above the row's own, that have another child further down. A row hangs on the
 * level right above it, so that level is in its list when the row is not the last there.
 */
export function linesOf(depths: readonly number[]): readonly (readonly number[])[] {
  const lines: (readonly number[])[] = []
  // From the last row up: the levels that have a child below the row being looked at, before anything that ends them.
  let open: readonly number[] = []
  for (const depth of depths.toReversed()) {
    const passing = open.filter((level) => level < depth)
    lines.push(passing)
    open = depth === 0 || passing.includes(depth - 1) ? passing : [...passing, depth - 1]
  }
  return lines.reverse()
}
