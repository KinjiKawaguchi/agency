// A JSON value as the fuzz test holds it, and the few things it does to one. Every function returns a new tree; none changes the one it was given.

/** A number the wire may carry that JavaScript cannot write as a JSON number (`1e999`, a number past 2^53): its text, put in place after the tree is written. */
export class Raw {
  constructor(readonly text: string) {}
}
export type Node = null | boolean | number | string | Raw | readonly Node[] | { readonly [key: string]: Node }

export type Path = ReadonlyArray<string | number>

const isRecord = (value: unknown): value is { readonly [key: string]: Node } => typeof value === 'object' && value !== null && !Array.isArray(value) && !(value instanceof Raw)

/** Every place in the tree, the root first, as the keys and indexes that lead to it. */
export function paths(tree: Node, prefix: Path = []): Path[] {
  if (Array.isArray(tree)) return [prefix, ...tree.flatMap((child, index) => paths(child as Node, [...prefix, index]))]
  if (isRecord(tree)) return [prefix, ...Object.entries(tree).flatMap(([key, child]) => paths(child, [...prefix, key]))]
  return [prefix]
}

export function valueAt(tree: Node, path: Path): Node | undefined {
  let current: Node | undefined = tree
  for (const step of path) {
    if (Array.isArray(current) && typeof step === 'number') current = current[step] as Node | undefined
    else if (isRecord(current) && typeof step === 'string') current = current[step]
    else return undefined
  }
  return current
}

/** The tree with the value at the path replaced; the root when the path is empty. */
export function replaceAt(tree: Node, path: Path, value: Node): Node {
  const [step, ...rest] = path
  if (step === undefined) return value
  if (Array.isArray(tree) && typeof step === 'number') return tree.map((child, index) => (index === step ? replaceAt(child as Node, rest, value) : child)) as Node
  if (isRecord(tree) && typeof step === 'string') return Object.fromEntries(Object.entries(tree).map(([key, child]) => [key, key === step ? replaceAt(child, rest, value) : child])) as Node
  return tree
}

/** The tree with the value at the path taken out: a key of an object, an element of an array. */
export function dropAt(tree: Node, path: Path): Node {
  const last = path[path.length - 1]
  if (last === undefined) return tree
  const parentPath = path.slice(0, -1)
  const parent = valueAt(tree, parentPath)
  if (Array.isArray(parent) && typeof last === 'number') return replaceAt(tree, parentPath, parent.filter((_child, index) => index !== last) as Node)
  if (isRecord(parent) && typeof last === 'string') return replaceAt(tree, parentPath, Object.fromEntries(Object.entries(parent).filter(([key]) => key !== last)) as Node)
  return tree
}

const MARK = '@@raw@@'

/** The text of the tree: a `Raw` as its own text, a lone surrogate as the escape `JSON.stringify` writes for it. */
export function write(tree: Node): string {
  const raws: string[] = []
  const text = JSON.stringify(tree, (_key, value: unknown) => {
    if (value instanceof Raw) {
      raws.push(value.text)
      return `${MARK}${raws.length - 1}${MARK}`
    }
    return value
  })
  return raws.length === 0 ? text : text.replace(new RegExp(`"${MARK}(\\d+)${MARK}"`, 'g'), (_whole, index: string) => raws[Number(index)] ?? 'null')
}

/** Every object key the tree uses. */
export function keysOf(tree: Node): string[] {
  return paths(tree).flatMap((path) => {
    const last = path[path.length - 1]
    return typeof last === 'string' ? [last] : []
  })
}

/** `depth` arrays inside one another around the value. */
export function nested(depth: number, value: Node = null): Node {
  let current: Node = value
  for (let level = 0; level < depth; level += 1) current = [current] as Node
  return current
}
