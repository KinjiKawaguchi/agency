import type { Meta, StoryObj } from '@storybook/react-vite'
import { Textarea } from './textarea'

const meta = { title: 'Parts/Textarea', component: Textarea, args: { 'aria-label': 'メッセージ', placeholder: '伝えたいことを書きます', rows: 1 } } satisfies Meta<typeof Textarea>

export default meta
type Story = StoryObj<typeof meta>

export const Empty: Story = { name: 'empty' }
export const Lines: Story = { name: 'as tall as its words', args: { defaultValue: '1行目\n2行目\n3行目' } }
