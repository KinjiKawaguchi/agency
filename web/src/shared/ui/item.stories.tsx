import type { Meta, StoryObj } from '@storybook/react-vite'
import { Button } from './button'
import { Info } from './info'
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from './item'

const meta = { title: 'Parts/Item', decorators: [(Story) => <div className="max-w-md">{Story()}</div>] } satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

export const Plain: Story = {
  name: 'a name alone',
  render: () => (
    <Item>
      <ItemContent>
        <ItemTitle>agency.example.com</ItemTitle>
      </ItemContent>
    </Item>
  ),
}

export const WithAnAction: Story = {
  name: 'with a line below, and what is done with it',
  render: () => (
    <Item>
      <ItemContent>
        <ItemTitle>音声をブラウザの提供元に送る</ItemTitle>
        <ItemDescription>文字にするために使われます。</ItemDescription>
      </ItemContent>
      <ItemActions>
        <Button size="sm">同意する</Button>
      </ItemActions>
    </Item>
  ),
}

export const WithInfo: Story = {
  name: 'explained behind an ⓘ',
  render: () => (
    <Item>
      <ItemContent>
        <ItemTitle>
          リクエストの宛先<Info label="リクエストの宛先とは">エージェントが宛先を決めずに送ったリクエストは、この人に届きます。</Info>
        </ItemTitle>
      </ItemContent>
    </Item>
  ),
}
