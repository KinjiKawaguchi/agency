import type { Meta, StoryObj } from '@storybook/react-vite'
import { PlainInput } from './plain-input'

const meta = { title: 'Parts/Plain input', component: PlainInput, args: { type: 'search', 'aria-label': '検索', placeholder: '名前で検索' } } satisfies Meta<typeof PlainInput>

export default meta
type Story = StoryObj<typeof meta>

export const Search: Story = { name: 'search' }
