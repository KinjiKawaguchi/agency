import { readFile } from 'node:fs/promises'
import type { Plugin } from 'vite'
import { partsOf, spriteOf } from '../src/icons/sprite.ts'

/**
 * The icons are one file shared with the iPhone and Android apps (`design/icons/icons.svg`), with the design's words and the symbols that are not adopted in it. The scripts need only the drawings of
 * the symbols that are drawn, each in one place: `icons.svg?frame` is what the script every page loads draws itself, and `icons.svg?pages` the others. A test reads the whole file (`?raw`).
 */
export function iconSprite(): Plugin {
  return {
    name: 'agency-icon-sprite',
    enforce: 'pre',
    async load(id) {
      const part = /design\/icons\/icons\.svg\?(frame|pages)$/.exec(id)?.[1]
      if (part !== 'frame' && part !== 'pages') return undefined
      return `export default ${JSON.stringify(partsOf(spriteOf(await readFile(id.replace(/\?.*$/, ''), 'utf8')))[part])}`
    },
  }
}
