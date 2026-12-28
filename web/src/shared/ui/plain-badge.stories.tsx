import type { Meta, StoryObj } from '@storybook/react-vite'
import { PlainBadge } from './plain-badge'

const meta = { title: 'Parts/Plain badge', component: PlainBadge, args: { variant: 'secondary', children: '責任者' } } satisfies Meta<typeof PlainBadge>

export default meta
type Story = StoryObj<typeof meta>

export const Secondary: Story = { name: 'secondary' }
export const Outline: Story = { name: 'outline', args: { variant: 'outline', children: '未参加' } }
