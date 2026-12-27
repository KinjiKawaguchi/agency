import type { Meta, StoryObj } from '@storybook/react-vite'
import { Badge } from './badge'
import { Item, ItemContent, ItemTitle } from './item'

const meta = { title: 'Parts/Badge', component: Badge } satisfies Meta<typeof Badge>

export default meta
type Story = StoryObj<typeof meta>

export const Secondary: Story = {
  name: 'says which one it is, beside a name',
  render: () => (
    <Item>
      <ItemContent>
        <ItemTitle>
          Chrome
          <Badge variant="secondary">このブラウザ</Badge>
        </ItemTitle>
      </ItemContent>
    </Item>
  ),
}

export const Good: Story = { name: 'says that something is in order', args: { variant: 'good', children: 'あります' } }
