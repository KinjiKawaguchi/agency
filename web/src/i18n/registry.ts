// The words of the screens are loaded with the code that reads them: a page that is fetched when a screen asks for it brings its own areas
// of the catalog (`areas/<area>.ts`, imported by each file that reads them), so that the script every page loads holds only what the first screen
// and the frame say. Reading an area nobody has loaded is a mistake in the code that reads it, so it fails and names the area.
import type { Messages } from './en'
import type { Locale } from './locale'

/** The areas of the catalog that are loaded with the code that reads them; the others (`core`) are loaded with the page's frame. */
export const LAZY_AREAS = ['unitResults', 'overview', 'people', 'org', 'chart', 'costs', 'members', 'history', 'outcomes', 'metrics', 'evaluation', 'deviceCustody', 'live', 'tickets', 'talk', 'devicesPage', 'settingsScreen', 'orgUnits', 'unitState', 'unitBudget', 'unitBudgetEditor', 'unitPerson', 'unitTasks'] as const
export type LazyArea = (typeof LAZY_AREAS)[number]

const loaded: Record<Locale, Map<string, unknown>> = { en: new Map(), ja: new Map() }

/** Puts an area's words in both catalogs; saying it again (a module that two pages import) changes nothing. */
export function registerWords<Area extends keyof Messages>(area: Area, words: Readonly<Record<Locale, Messages[Area]>>): void {
  loaded.en.set(area, words.en)
  loaded.ja.set(area, words.ja)
}

/** The catalog of a language as far as it is loaded; an area that is not loaded fails when it is read. */
export function catalogOf(locale: Locale): Messages {
  return new Proxy({} as Messages, {
    get: (_target, area) => {
      if (typeof area !== 'string') return undefined
      const found = loaded[locale].get(area)
      if (found === undefined) throw new Error(`The words of "${area}" are not loaded: the file that reads them has to import 'i18n/areas/${area}' (see src/i18n/registry.ts).`)
      return found
    },
    has: (_target, area) => typeof area === 'string' && loaded[locale].has(area),
    ownKeys: () => [...loaded[locale].keys()],
    getOwnPropertyDescriptor: (_target, area) => (typeof area === 'string' && loaded[locale].has(area) ? { enumerable: true, configurable: true, value: loaded[locale].get(area) } : undefined),
  })
}
