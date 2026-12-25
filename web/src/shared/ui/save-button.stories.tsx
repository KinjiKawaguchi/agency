import type { Meta, StoryObj } from '@storybook/react-vite'
import { SaveButton } from './save-button'

const meta = {
  title: 'Parts/SaveButton',
  component: SaveButton,
  args: { status: 'idle', words: { idle: '保存', pending: '保存中', success: '保存しました', error: 'もう一度保存' } },
} satisfies Meta<typeof SaveButton>

export default meta
type Story = StoryObj<typeof meta>

export const Idle: Story = { name: 'idle' }
export const Pending: Story = { name: 'pending', args: { status: 'pending' } }
export const Success: Story = { name: 'success', args: { status: 'success' } }
export const Failed: Story = { name: 'error', args: { status: 'error' } }
