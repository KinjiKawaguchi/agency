import fsd from '@feature-sliced/steiger-plugin'
import { defineConfig } from 'steiger'

// The borders between the folders of Feature-Sliced Design (README.md, "Layout"). A folder that is not one of its layers is not judged here: src/shared/lowerFolders.test.ts holds the rules for those.
export default defineConfig([
  ...fsd.configs.recommended,
  {
    // Each has a second user in a folder that is not a layer yet, which Steiger does not count: the talk writes drafts, and a unit's plugin draws an explanation. A line goes when that screen has moved.
    files: ['./src/features/draft/**', './src/entities/explanation/**'],
    rules: { 'fsd/insignificant-slice': 'off' },
  },
])
