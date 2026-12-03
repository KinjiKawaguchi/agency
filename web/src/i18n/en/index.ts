// Every user-visible string lives in this catalog, one module per area of the app. Other locales implement the same `Messages` type,
// so a missing or mistyped key is a compile error. The areas are not listed here: each file of `en/` adds its own to `EnglishWords` (see ../words.ts), and each area
// registers itself (`areas/<area>.ts`).
import '../areas/all'
import { catalogOf } from '../registry'
import type { Around } from './around'
import type { EnglishWords } from '../words'

export type { Around } from './around'

type Widen<T> = T extends string
  ? string
  : T extends readonly [string, string]
    ? Around
    : T extends readonly string[]
      ? readonly string[]
      : T extends (...args: infer A) => infer R
        ? (...args: A) => Widen<R>
        : T extends object
          ? { -readonly [K in keyof T]: Widen<T[K]> }
          : T

export type Messages = Widen<EnglishWords>

/** Every area, for a test or a tool that needs the whole catalog. A page takes its words from its own areas (`areas/<area>.ts`), never from this: the code of a page that imports it loads every area. */
export const en: Messages = catalogOf('en')
