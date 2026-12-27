import type { Meta, StoryObj } from '@storybook/react-vite'
import { Icon } from '../../icons/Icon'
import { Alert, AlertDescription } from './alert'

const meta = { title: 'Parts/Alert', component: Alert } satisfies Meta<typeof Alert>
export default meta
type Story = StoryObj<typeof meta>

export const Advice: Story = {
  name: 'a word of advice',
  render: () => (
    <Alert>
      <Icon name="info" />
      <AlertDescription>1文字でも違うときは、承認しないでください。</AlertDescription>
    </Alert>
  ),
}

export const Destructive: Story = {
  name: 'what went wrong',
  render: () => (
    <Alert variant="destructive" role="alert">
      <Icon name="info" />
      <AlertDescription>ノードにつながりませんでした。</AlertDescription>
    </Alert>
  ),
}
