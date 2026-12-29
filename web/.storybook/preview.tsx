import type { Preview } from '@storybook/react-vite'
import { IconSprite } from '../src/icons/IconSprite'
import { fetchPageIcons } from '../src/icons/pageIcons'
import '../src/theme/tokens.css'
import '../src/theme/base.css'
import '../src/shared/ui/theme.css'

// The stories are written in Japanese, and base.css breaks its lines by phrase.
document.documentElement.lang = 'ja'

void fetchPageIcons()

const preview: Preview = {
  parameters: { layout: 'padded' },
  // A page holds the icons once, and each Icon draws from them (src/app/App.tsx).
  decorators: [
    (Story) => (
      <>
        <IconSprite />
        <Story />
      </>
    ),
  ],
}

export default preview
