import type { Meta, StoryObj } from '@storybook/react-vite'
import { PlainSwitch } from './plain-switch'

const meta = { title: 'Parts/Plain switch', component: PlainSwitch, args: { 'aria-label': '開発の数字', isOn: true, onPress: () => undefined } } satisfies Meta<typeof PlainSwitch>

export default meta
type Story = StoryObj<typeof meta>

export const On: Story = { name: 'on' }
export const Off: Story = { name: 'off', args: { isOn: false } }
export const Busy: Story = { name: 'busy', args: { isBusy: true } }
