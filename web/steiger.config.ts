import fsd from '@feature-sliced/steiger-plugin'
import { defineConfig } from 'steiger'

// The borders between the folders of Feature-Sliced Design (README.md, "Layout"). A folder that is not one of its layers is not judged here: src/shared/lowerFolders.test.ts holds the rules for those.
export default defineConfig([
  ...fsd.configs.recommended,
  {
    // "Talk to" has one user, the organization's page (`pages/org-chart`), and is kept apart from it as a feature: an action on an agent, not a part of one page.
    files: ['./src/features/talk-to/**'],
    rules: { 'fsd/insignificant-slice': 'off' },
  },
])
