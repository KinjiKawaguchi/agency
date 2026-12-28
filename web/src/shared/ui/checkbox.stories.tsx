import type { Meta, StoryObj } from '@storybook/react-vite'
import { Checkbox } from './checkbox'

const meta = { title: 'Parts/Checkbox', component: Checkbox, args: { 'aria-label': 'チーム', defaultChecked: true } } satisfies Meta<typeof Checkbox>

export default meta
type Story = StoryObj<typeof meta>

export const On: Story = { name: 'on' }
export const Off: Story = { name: 'off', args: { defaultChecked: false } }
export const Disabled: Story = { name: 'disabled', args: { disabled: true } }
