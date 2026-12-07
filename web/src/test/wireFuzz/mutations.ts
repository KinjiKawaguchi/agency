import { EDGE_VALUES } from './edges'
import type { FuzzRandom } from './random'
import { Raw, dropAt, keysOf, nested, paths, replaceAt, valueAt, write, type Node } from './tree'

/** The bytes of an answer: text, or bytes that are not text. */
export type Body = string | Uint8Array

/** Text that is not JSON, or JSON that is not the answer of a route: what a proxy, a captive portal or a broken node sends. */
const NOT_JSON = ['', ' ', '<html><body>Bad gateway</body></html>', 'null', 'true', '12', '"text"', '[]', '{}', '[[[[', '{"a":', "{'a':1}", 'undefined', '\u0000\u0000', '\ufeff{}']

/** The most bytes of one case. */
const MOST_BYTES = 1_000_000

const WORDS = ['', 'a', 'acme', 'app', '0', '2026-01-01T00:00:00Z', 'x'.repeat(2000), '\u202e', '\ud800', '😀', 'null']

/** A random JSON tree from the key names the fixtures use, up to `depth` levels. */
function randomTree(keys: readonly string[], random: FuzzRandom, depth: number): Node {
  const kind = random.int(depth <= 0 ? 6 : 9)
  if (kind === 0) return null
  if (kind === 1) return random.chance(50)
  if (kind === 2) return random.pick([0, 1, -1, 2, 7, 1.5, 2 ** 31, 2 ** 53, -(2 ** 63), 1e21])
  if (kind === 3) return new Raw(random.pick(['1e999', '-1e999', '9007199254740993', '18446744073709551616']))
  if (kind === 4 || kind === 5) return random.pick(WORDS)
  if (kind === 6) return Array.from({ length: random.int(5) }, () => randomTree(keys, random, depth - 1))
  return Object.fromEntries(Array.from({ length: random.int(8) }, () => [random.pick(keys), randomTree(keys, random, depth - 1)]))
}

/** One change to a place of the tree. `others` are the values of other answers, to be put where they do not belong. */
function mutate(tree: Node, random: FuzzRandom, others: readonly Node[], keys: readonly string[], mayGrow: boolean): Node {
  const places = paths(tree)
  const place = random.pick(places)
  const current = valueAt(tree, place)
  // A change that makes the tree many times as large is made once in an input, or three of them would multiply (40 times 40 times 40) and the machine would run out of memory.
  switch (mayGrow ? random.int(9) : random.int(4) + random.int(2) * 5) {
    case 0:
      return dropAt(tree, place)
    case 1:
      return replaceAt(tree, place, random.pick(EDGE_VALUES))
    case 2:
      return replaceAt(tree, place, randomTree(keys, random, 2))
    case 3:
      return replaceAt(tree, place, valueAt(random.pick(others), random.pick(paths(random.pick(others)))) ?? null)
    case 4:
      return Array.isArray(current) && current.length > 0 ? replaceAt(tree, place, Array.from({ length: 40 }, () => current[random.int(current.length)] as Node)) : replaceAt(tree, place, nested(1 + random.int(1000)))
    case 5:
      return typeof current === 'string' ? replaceAt(tree, place, current + random.pick(WORDS)) : replaceAt(tree, place, random.pick(WORDS))
    case 6:
      return typeof current === 'number' ? replaceAt(tree, place, random.pick([-current, current * 2 ** 40, current + 0.5, 0, -1])) : replaceAt(tree, place, 0)
    case 7:
      return replaceAt(tree, place, null)
    default:
      return replaceAt(tree, place, [])
  }
}

/** The answer of one case: a fixture changed in one to three places, or text that is not JSON, or text cut short, or bytes that are not text, or JSON made at random. */
export function makeInput(fixtures: readonly Node[], keys: readonly string[], random: FuzzRandom): Body {
  const kind = random.int(100)
  if (kind < 4) return random.pick(NOT_JSON)
  if (kind < 8) return new Uint8Array([0x7b, 0x22, 0x61, 0x22, 0x3a, 0x22, 0xff, 0xfe, 0xc0, 0x80, 0x22, 0x7d])
  if (kind < 22) return write(randomTree(keys, random, 4))
  const base = random.pick(fixtures)
  let tree = base
  for (let count = 1 + random.int(3); count > 0; count -= 1) tree = mutate(tree, random, fixtures, keys, count === 1)
  const text = write(tree)
  // A tree that has grown past what a node answers is cut: a test of the reader is no test of the memory of the machine.
  if (text.length > MOST_BYTES) return text.slice(0, MOST_BYTES)
  return kind < 28 ? text.slice(0, random.int(text.length + 1)) : text
}

/** Every key name of the fixtures, sorted: the names a random tree is made from. */
export const keysOfAll = (fixtures: readonly Node[]): string[] => [...new Set(fixtures.flatMap(keysOf))].sort()
