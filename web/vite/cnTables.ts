import type { Plugin } from 'vite'
import { build } from 'cn/build'

const ID = '\0cn-of-the-client'

/** Where the classes are named: every source of the client. */
export const CLASS_SOURCES = ['src/**/*.{ts,tsx}']

/**
 * `cn` joins classes, and where two set the same thing the later one stays. To know which do, the package brings a table of every class of Tailwind, half of its weight. In a build it gets the package's
 * own table cut to the kinds of class that the client's sources name (`cn build`). The rules are the package's as they are (`css: false`: the names of the app's theme add none), so a class
 * is joined as with the whole table, which the dev server and the tests use.
 */
export function cnTables(): Plugin {
  return {
    name: 'agency-cn-tables',
    enforce: 'pre',
    apply: 'build',
    resolveId: (id) => (id === 'cn' ? ID : undefined),
    async load(id) {
      if (id !== ID) return undefined
      const { source } = await build({ content: CLASS_SOURCES, css: false, out: 'node_modules/.cache/cn/tables.js' })
      const tables = source.replace(/^export default /m, 'const tables = ')
      if (tables === source) this.error('cn build wrote no default export: the table of the classes is not where this looks for it')
      return `${tables}\nimport { createCn } from 'cn/engine'\nexport const cn = createCn(tables)\n`
    },
  }
}
