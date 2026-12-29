import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { cnTables } from './vite/cnTables.ts'
import { iconSprite } from './vite/iconSprite.ts'
import { mockNodePlugin } from './vite/mock-node-plugin.ts'

export default defineConfig({
  plugins: [react(), tailwindcss(), mockNodePlugin(), iconSprite(), cnTables()],
  // `@/` is `src/`, the way shadcn writes an import from one part to another (tsconfig.json, components.json).
  resolve: { tsconfigPaths: true },
  // Keep initial code together while shared lazy helpers get independent chunks,
  // so importing a chart helper does not also load the unit and person screens.
  build: { rolldownOptions: { output: { codeSplitting: {
    groups: [
      { name: 'initial', tags: ['$initial'] },
      // The first post and the desk both read the explanation capability and comment locations.
      // Keep those helpers independent so the post does not import the entire desk.
      { name: 'requestReading', test: /\/inbox\/.*\/(useRichRequests|placedComment)\.ts$/, includeDependenciesRecursively: false },
    ],
  } } } },
  // The icons are one file shared with the iPhone and Android apps (design/icons), outside this folder: this folder and that one are what the dev server and the tests may read.
  server: { fs: { allow: ['.', '../design/icons'] } },
  // The end-to-end tests reach the preview server under a named host, as a tunnel does.
  preview: { allowedHosts: ['.test', '.localhost'] },
})
