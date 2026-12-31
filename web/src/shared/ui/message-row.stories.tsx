import type { Meta, StoryObj } from '@storybook/react-vite'
import { MessageRow, OthersWords, OwnWords } from './message-row'

const meta = { title: 'Parts/MessageRow', decorators: [(Story) => <div className="flex max-w-md flex-col gap-4">{Story()}</div>] } satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

const LONG = `https://app.example.com/${'a'.repeat(120)}`

export const Quiet: Story = {
  name: 'the name and the time for a screen reader alone',
  render: () => (
    <>
      <MessageRow isMine who="あなた" facts={<time>8分前</time>}><OwnWords text="レビューはどこまで進んでいますか。" /></MessageRow>
      <MessageRow isMine={false} who="Designer" facts={<time>5分前</time>}><OthersWords>終わりました。</OthersWords></MessageRow>
    </>
  ),
}

export const Named: Story = {
  name: 'the name and the time over the words',
  render: () => (
    <>
      <MessageRow isMine isHeadSeen who="あなた" facts={<time>8分前</time>}><OwnWords text="レビューはどこまで進んでいますか。" /></MessageRow>
      <MessageRow isMine={false} isHeadSeen who="Designer" facts={<><span>「青」を選びました</span><time>5分前</time></>}><OthersWords>{'終わりました。\n確認をお願いします。'}</OthersWords></MessageRow>
    </>
  ),
}

export const Waiting: Story = { name: 'one that is not taken yet', render: () => <MessageRow isMine who="あなた"><OwnWords text="お願いします。" waiting="queued" beside="…" /></MessageRow> }

export const Long: Story = {
  name: 'long words, which break and do not widen the line',
  render: () => (
    <>
      <MessageRow isMine isHeadSeen who="あなた" facts={<time>8分前</time>}><OwnWords text={LONG} /></MessageRow>
      <MessageRow isMine={false} isHeadSeen who={LONG} facts={<time>5分前</time>}><OthersWords>{LONG}</OthersWords></MessageRow>
    </>
  ),
}
