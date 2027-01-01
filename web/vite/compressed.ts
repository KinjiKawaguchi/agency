import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'
import type { Plugin } from 'vite'

/** What is compressed: scripts and style sheets under `assets/`, which are the same for everybody. The node sends no other file compressed (crates/agency-adapters/src/client_api/pages.rs). */
const COMPRESSED = /^assets\/.+\.(?:js|css)$/

/**
 * Writes each built script and style sheet a second time, compressed, beside itself (`assets/index-1a2b.js.gz`). The node embeds both and sends the one the browser can read, so nothing is compressed
 * while somebody waits. The page's HTML gets no such file: the node writes the page's token into it.
 */
export function compressed(): Plugin {
  return {
    name: 'agency-compressed',
    apply: 'build',
    // The files are read as they were written: other steps of the build still change a script after it was generated.
    writeBundle({ dir }, bundle) {
      if (dir === undefined) throw new Error('The build names no folder for its files: see vite/compressed.ts')
      for (const file of Object.keys(bundle).filter((name) => COMPRESSED.test(name))) writeFileSync(join(dir, `${file}.gz`), gzipSync(readFileSync(join(dir, file)), { level: 9 }))
    },
  }
}
