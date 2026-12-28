import type { Meta, StoryObj } from '@storybook/react-vite'
import { Bubble, BubbleContent } from './bubble'
import { Marker, MarkerContent } from './marker'
import { Message, MessageContent } from './message'

const meta = { title: 'Parts/Message', decorators: [(Story) => <div className="flex max-w-md flex-col gap-4">{Story()}</div>] } satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

const Mine = ({ text }: { text: string }) => (
  <Message align="end">
    <MessageContent>
      <Bubble variant="secondary">
        <BubbleContent>{text}</BubbleContent>
      </Bubble>
    </MessageContent>
  </Message>
)

const Reply = ({ text }: { text: string }) => (
  <Message>
    <MessageContent>
      <Bubble variant="ghost">
        <BubbleContent>{text}</BubbleContent>
      </Bubble>
    </MessageContent>
  </Message>
)

export const Own: Story = { name: 'one’s own, in a bubble at the right', render: () => <Mine text="レビューはどこまで進んでいますか。" /> }

export const Answer: Story = { name: 'a reply, as plain text', render: () => <Reply text="終わりました。修正は次のビルドに入ります。" /> }

export const Long: Story = {
  name: 'long words, which break and do not widen the line',
  render: () => (
    <>
      <Mine text={`https://app.example.com/${'a'.repeat(120)}`} />
      <Reply text={`https://app.example.com/${'b'.repeat(120)}`} />
    </>
  ),
}

export const AfterAPause: Story = {
  name: 'the time after a pause',
  render: () => (
    <>
      <Mine text="お願いします。" />
      <Marker>
        <MarkerContent>昨日 14:20</MarkerContent>
      </Marker>
      <Reply text="終わりました。" />
    </>
  ),
}
