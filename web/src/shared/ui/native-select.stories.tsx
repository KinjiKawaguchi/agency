import type { Meta, StoryObj } from '@storybook/react-vite'
import { NativeSelect, NativeSelectOption } from './native-select'

const meta = {
  title: 'Parts/Native select',
  component: NativeSelect,
  args: { 'aria-label': '数字', children: [<NativeSelectOption key="a" value="a">起動率</NativeSelectOption>, <NativeSelectOption key="b" value="b">利用者数</NativeSelectOption>] },
} satisfies Meta<typeof NativeSelect>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = { name: 'default' }
export const Disabled: Story = { name: 'disabled', args: { disabled: true } }
