import type { Meta, StoryObj } from '@storybook/react-vite'
import { PlainButton } from './plain-button'

const meta = { title: 'Parts/Plain button', component: PlainButton, args: { look: 'outline', children: 'もう一度読み込む' } } satisfies Meta<typeof PlainButton>

export default meta
type Story = StoryObj<typeof meta>

export const Outline: Story = { name: 'outline' }
export const OutlineLarge: Story = { name: 'outline, large', args: { look: 'outlineLarge', children: '目標を決める' } }
export const Primary: Story = { name: 'primary', args: { look: 'primary', children: '取り消す' } }
export const PrimaryLarge: Story = { name: 'primary, large', args: { look: 'primaryLarge', children: '作る' } }
export const Ghost: Story = { name: 'ghost', args: { look: 'ghost', children: 'すべて外す' } }
export const Row: Story = { name: 'row', args: { look: 'row', children: '通知' } }
export const Heading: Story = { name: 'heading', args: { look: 'heading', children: '組織図' } }
export const Back: Story = { name: 'back', args: { look: 'back', children: '設定' } }
export const Bare: Story = { name: 'bare', args: { look: 'bare', children: '見た目を持たないボタン' } }
