import { Raw, type Node, type Path, nested, paths, replaceAt } from './tree'

/** What a value of an answer could be instead, at its edges: the wrong type, the empty, the huge, the hidden, the nested. */
export const EDGE_VALUES: readonly Node[] = [
  null,
  true,
  false,
  0,
  -1,
  1.5,
  2 ** 53,
  -(2 ** 53),
  1e21,
  1e308,
  new Raw('1e999'),
  new Raw('-1e999'),
  new Raw('9007199254740993'),
  new Raw('18446744073709551616'),
  new Raw('1e-400'),
  new Raw('-0'),
  '',
  ' ',
  'x'.repeat(5000),
  '\u202e\u0000\u2028',
  '\ud800',
  '😀'.repeat(300),
  '../..',
  '2026-02-30T25:61:61Z',
  '2026-02-28',
  'NaN',
  [],
  {},
  [null],
  { a: null },
  nested(200),
  // Timestamp readers must accept real UTC boundaries as well as rejecting impossible dates.
  '2024-02-29T23:59:59.999999999Z',
  '2027-01-01T00:00:00Z',
]

/** The fixture with the value at each place of it replaced by each edge value, as one input each: where the answer could be wrong, one value at a time. */
export function edgeInputs(fixture: Node): Node[] {
  return paths(fixture).flatMap((path: Path) => EDGE_VALUES.map((value) => replaceAt(fixture, path, value)))
}
