// The shape of an answer, said once and checked before a screen sees it: a field the type of the answer says is there is there and is what the type says (text, a finite number, a flag,
// a list, an object), at every depth, so that no screen indexes into what is not there. A word of a closed set (a state, a kind) is only checked to be text: a node newer than the
// page may send one the page has not heard of, and the screens say what they do with a word they do not know. What is wrong is named by its place (`orgs.teams.label`), made of the
// names of the fields only, never of what the node sent.
//
// The checks do not copy the answer: what was checked is what the screens get, with any field the node adds that the page does not read.
import { MalformedAnswer } from './malformedAnswer'

type Raw = Record<string, unknown>

/** What checks one value: it throws `MalformedAnswer` naming `at` when the value is not what it should be. */
export interface Shape<T> {
  readonly check: (value: unknown, at: string) => void
  /** Phantom: the type the checked value is taken for. */
  readonly of?: T
}

/** A shape for a field the answer may leave out; it is not there, never `null`. */
export interface OptionalShape<T> extends Shape<T> {
  readonly isOptional: true
}

const isObject = (value: unknown): value is Raw => typeof value === 'object' && value !== null && !Array.isArray(value)

const fail = (at: string): never => {
  throw new MalformedAnswer(at)
}

export const text: Shape<string> = { check: (value, at) => typeof value === 'string' || fail(at) }
// `Number.isFinite` is false for anything that is not a number, so it alone says a finite number.
export const count: Shape<number> = { check: (value, at) => Number.isFinite(value) || fail(at) }
export const flag: Shape<boolean> = { check: (value, at) => typeof value === 'boolean' || fail(at) }

/** Whatever the node sends there: for a field whose reader looks at its own shape (the guest of `Me`, which a client must take as a guest in any shape). */
export const anything = <T>(): Shape<T> => ({ check: () => undefined })

/** A word of a closed set, as text: see the head of this file. */
export const word = <T extends string>(): Shape<T> => text as Shape<string> as Shape<T>

export const list = <T>(item: Shape<T>): Shape<T[]> => ({
  check: (value, at) => {
    if (!Array.isArray(value)) return fail(at)
    for (const one of value) item.check(one, at)
  },
})

/** An object whose every value has the shape (a map from a name to a number, say). */
export const dict = <T>(item: Shape<T>): Shape<{ [key in string]: T }> => ({
  check: (value, at) => {
    if (!isObject(value)) return fail(at)
    for (const one of Object.values(value)) item.check(one, at)
  },
})

export const maybe = <T>(shape: Shape<T>): OptionalShape<T> => ({ ...shape, isOptional: true })

/** The shape of each field of `T`: a field that `T` may leave out is given as `maybe(...)`, and the compiler asks for it. */
export type Fields<T> = { [K in keyof T]-?: {} extends Pick<T, K> ? OptionalShape<Exclude<T[K], undefined>> : Shape<T[K]> }

export const obj = <T extends object>(fields: Fields<T>): Shape<T> => ({
  check: (value, at) => {
    if (!isObject(value)) return fail(at)
    for (const [name, shape] of Object.entries(fields) as Array<[string, Shape<unknown> & { isOptional?: true }]>) {
      const place = at === '' ? name : `${at}.${name}`
      if (!Object.hasOwn(value, name)) {
        if (shape.isOptional !== true) fail(place)
        continue
      }
      shape.check(value[name], place)
    }
  },
})

/**
 * An object of which the page reads only some fields: those are checked, the others are not asked for, and it is taken as the whole `T` that the node gave. The compiler asks for the shape of
 * each field named in `K`, as `obj` does.
 */
export const partOf = <T extends object, K extends keyof T>(fields: Fields<Pick<T, K>>): Shape<T> => obj<Pick<T, K>>(fields) as Shape<unknown> as Shape<T>

/**
 * An object that says what it is by one field (`kind`, `type`): the variant that word names is checked; a word that names none is an object of a kind the page does not know,
 * which is let through as long as it says its word.
 */
export const tagged = <T>(tag: string, variants: Readonly<Record<string, Shape<object>>>): Shape<T> => ({
  check: (value, at) => {
    if (!isObject(value) || typeof value[tag] !== 'string') return fail(at)
    const variant = Object.hasOwn(variants, value[tag]) ? variants[value[tag]] : undefined
    variant?.check(value, at)
  },
})

/** Reads an answer with a shape: the answer itself, or `MalformedAnswer`. */
/** `shape` may check only part of `T`: the part the page reads. */
export const reading =
  <T>(shape: Shape<Partial<T>>, what: string) =>
  (raw: unknown): T => {
    shape.check(raw, what)
    return raw as T
  }
