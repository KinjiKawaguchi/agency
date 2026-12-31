import type { Meta, StoryObj } from '@storybook/react-vite'
import { IconButton } from '@/icons/IconButton'
import { WriteBox, WriteField, WriteSend } from './write-box'

const meta = { title: 'Parts/WriteBox', decorators: [(Story) => <div className="max-w-md">{Story()}</div>] } satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

const Box = ({ text, isOver }: { text: string; isOver?: boolean }) => (
  <WriteBox voice={<IconButton icon="mic" />} send={<WriteSend label="送信" disabled={text === '' || isOver === true} />}>
    <WriteField aria-label="メッセージ" placeholder="Designerへのコメント" defaultValue={text} aria-invalid={isOver} />
  </WriteBox>
)

export const Empty: Story = { name: 'empty', render: () => <Box text="" /> }
export const Words: Story = { name: 'with words', render: () => <Box text="青でお願いします。" /> }
export const Lines: Story = { name: 'as tall as its words', render: () => <Box text={'1行目\n2行目\n3行目'} /> }
export const Over: Story = { name: 'more than can be sent', render: () => <Box text="長すぎる言葉" isOver /> }
export const Bare: Story = {
  name: 'without voice, where nothing can be sent',
  render: () => <WriteBox voice={null} send={null}><WriteField aria-label="メッセージ" defaultValue="下書き" /></WriteBox>,
}
