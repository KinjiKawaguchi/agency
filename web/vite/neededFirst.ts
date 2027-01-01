import { fileURLToPath } from 'node:url'
import type { Plugin } from 'vite'

/** Vite's own loader, which every `import()` of the built client goes through. */
const LOADER = /^\0vite\/preload-helper\.js$/
const EXPORT = 'export const __vitePreload = '
const NEEDED = fileURLToPath(new URL('../src/shared/lib/loading/neededFiles.ts', import.meta.url))

/**
 * Makes every `import()` of the built client wait until the scripts it needs are here (src/shared/lib/loading/neededFiles.ts), in the one place they all go through. Vite's loader asks for
 * them ahead too, but imports whether they come or not; it finds them asked for, and sees to the style sheets at the same time. The build stops where the loader is no longer written as this expects.
 */
export function neededFirst(): Plugin {
  let isIn = false
  return {
    name: 'agency-needed-first',
    apply: 'build',
    buildStart() {
      isIn = false
    },
    transform: {
      filter: { id: LOADER },
      handler(code) {
        if (code.split(EXPORT).length !== 2) throw new Error('Vite’s loader of files on demand is written in another way: see vite/neededFirst.ts')
        isIn = true
        return {
          code: `import { importOnceHere } from ${JSON.stringify(NEEDED)};${code.replace(EXPORT, 'const vitePreload = ')};
export const __vitePreload = (load, files, importer) => importOnceHere((files ?? []).map((file) => assetsURL(file, importer)), load, (once) => vitePreload(once, files, importer))`,
          map: null,
        }
      },
    },
    // Without this a loader under another name would be built as it is, and only WebKit would show it.
    generateBundle() {
      if (!isIn) throw new Error('Vite’s loader of files on demand was not seen: see vite/neededFirst.ts')
    },
  }
}
