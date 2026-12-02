import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { iconSprite } from './vite/iconSprite.ts'
import { mockNodePlugin } from './vite/mock-node-plugin.ts'

export default defineConfig({
  plugins: [react(), mockNodePlugin(), iconSprite()],
  // The icons are one file shared with the iPhone and Android apps (design/icons), outside this folder: this folder and that one are what the dev server and the tests may read.
  server: { fs: { allow: ['.', '../design/icons'] } },
  // The end-to-end tests reach the preview server under a named host, as a tunnel does.
  preview: { allowedHosts: ['.test', '.localhost'] },
})
