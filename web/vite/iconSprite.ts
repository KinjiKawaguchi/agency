import { readFile } from 'node:fs/promises'
import type { Plugin } from 'vite'
import { spriteOf } from '../src/icons/sprite.ts'

/**
 * The icons are one file shared with the iPhone and Android apps (`design/icons/icons.svg`), with the design's words and the symbols that are not adopted in it. The script needs only the drawings of
 * the symbols that are drawn: this is what `icons.svg?raw` is in a build, which saves the rest from every page's first script. A test reads the whole file.
 */
export function iconSprite(): Plugin {
  return {
    name: 'agency-icon-sprite',
    enforce: 'pre',
    async load(id) {
      if (!/design\/icons\/icons\.svg\?raw$/.test(id)) return undefined
      return `export default ${JSON.stringify(spriteOf(await readFile(id.replace(/\?raw$/, ''), 'utf8')))}`
    },
  }
}
