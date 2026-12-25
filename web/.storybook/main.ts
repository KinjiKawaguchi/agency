import type { StorybookConfig } from '@storybook/react-vite'

// The catalogue of the common parts. It is for development alone: nothing of it is in the client that is built.
const config: StorybookConfig = {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  core: { disableTelemetry: true },
}

export default config
