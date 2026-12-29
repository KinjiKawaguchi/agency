import type { Meta, StoryObj } from '@storybook/react-vite'
import { Command } from './command'

const meta = { title: 'Parts/Command', component: Command, args: { children: 'agency root-recovery --org acme' } } satisfies Meta<typeof Command>

export default meta
type Story = StoryObj<typeof meta>

export const Short: Story = { name: 'short' }
export const Narrow: Story = { name: 'wider than its place', decorators: [(Story) => <div style={{ width: 200 }}><Story /></div>] }
