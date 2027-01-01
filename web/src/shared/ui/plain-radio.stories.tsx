import type { Meta, StoryObj } from '@storybook/react-vite'
import { PlainRadio } from './plain-radio'

const meta = { title: 'Parts/Plain radio', component: PlainRadio, args: { name: 'plain-radio', 'aria-label': '選ぶ', defaultChecked: true } } satisfies Meta<typeof PlainRadio>

export default meta
type Story = StoryObj<typeof meta>

export const Chosen: Story = { name: 'chosen' }
export const Open: Story = { name: 'not chosen', args: { defaultChecked: false } }
export const Off: Story = { name: 'disabled', args: { defaultChecked: false, disabled: true } }
