import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { cnTables } from './vite/cnTables.ts'
import { compressed } from './vite/compressed.ts'
import { iconSprite } from './vite/iconSprite.ts'
import { mockNodePlugin } from './vite/mock-node-plugin.ts'
import { neededFirst } from './vite/neededFirst.ts'
import { sharedParts } from './vite/sharedParts.ts'

export default defineConfig({
  plugins: [react(), tailwindcss(), mockNodePlugin(), iconSprite(), cnTables(), neededFirst(), compressed()],
  // `@/` is `src/`, the way shadcn writes an import from one part to another (tsconfig.json, components.json).
  resolve: { tsconfigPaths: true },
  // Keep initial code together while shared lazy helpers get independent chunks,
  // so importing a chart helper does not also load the unit and person screens.
  build: { rolldownOptions: { output: { codeSplitting: {
    groups: [
      { name: 'initial', tags: ['$initial'] },
      ...sharedParts.map(({ name, files }) => ({ name, test: (id: string) => files.some((file) => id.endsWith(`/src/${file}`)), includeDependenciesRecursively: false })),
    ],
  } } } },
  // The icons are one file shared with the iPhone and Android apps (design/icons), outside this folder: this folder and that one are what the dev server and the tests may read.
  server: { fs: { allow: ['.', '../design/icons'] } },
  // The end-to-end tests reach the preview server under a named host, as a tunnel does.
  preview: { allowedHosts: ['.test', '.localhost'] },
})
