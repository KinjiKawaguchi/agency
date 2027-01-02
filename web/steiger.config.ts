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
  {
    // An agent's timeline is kept apart from the organization's page: it is the one part for every screen that shows an agent, a name card as much as the page.
    files: ['./src/entities/timeline/**'],
    rules: { 'fsd/insignificant-slice': 'off' },
  },
  {
    // What a version of the org changes, in words, is kept apart from the page of the history: a change that waits for a signature is made of the same lines.
    files: ['./src/entities/org-change/**'],
    rules: { 'fsd/insignificant-slice': 'off' },
  },
  {
    // The organization's page uses these, and so does the card on a name (`entities/participant`), through `@x`: a use that the rule does not count.
    files: ['./src/entities/presence/**', './src/entities/task/**'],
    rules: { 'fsd/insignificant-slice': 'off' },
  },
])
