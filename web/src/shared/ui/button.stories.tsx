import type { Meta, StoryObj } from '@storybook/react-vite'
import { Icon } from '../../icons/Icon'
import { Button } from './button'

const meta = { title: 'Parts/Button', component: Button, args: { children: '保存' } } satisfies Meta<typeof Button>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = { name: 'default' }
export const Outline: Story = { name: 'outline', args: { variant: 'outline' } }
export const Secondary: Story = { name: 'secondary', args: { variant: 'secondary' } }
export const Ghost: Story = { name: 'ghost', args: { variant: 'ghost', children: 'やめる' } }
export const Destructive: Story = { name: 'destructive', args: { variant: 'destructive', children: '外す' } }
export const Link: Story = { name: 'link', args: { variant: 'link', children: '詳しく見る' } }
export const Small: Story = { name: 'sm', args: { variant: 'outline', size: 'sm' } }
export const Large: Story = { name: 'lg', args: { variant: 'outline', size: 'lg' } }
export const DefaultDisabled: Story = { name: 'default, disabled', args: { disabled: true } }
export const DestructiveDisabled: Story = { name: 'destructive, disabled', args: { variant: 'destructive', children: '外す', disabled: true } }
export const WithIcon: Story = {
  name: 'with icon',
  args: {
    variant: 'outline',
    children: (
      <>
        <Icon name="add" />
        追加
      </>
    ),
  },
}
export const IconOnly: Story = { name: 'icon', args: { variant: 'ghost', size: 'icon', 'aria-label': '追加', children: <Icon name="add" /> } }
