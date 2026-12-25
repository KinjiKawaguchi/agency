import type { Meta, StoryObj } from '@storybook/react-vite'
import { useState, type ComponentProps } from 'react'
import { SwitchRow } from './switch-row'

function Kept({ checked: first, ...rest }: Omit<ComponentProps<typeof SwitchRow>, 'onChange'>) {
  const [checked, setChecked] = useState(first)
  return (
    <div className="max-w-md">
      <SwitchRow {...rest} checked={checked} onChange={setChecked} />
    </div>
  )
}

const meta = { title: 'Parts/Switch', component: Kept, args: { label: 'このブラウザに通知する', checked: true } } satisfies Meta<typeof Kept>

export default meta
type Story = StoryObj<typeof meta>

export const On: Story = { name: 'on' }
export const Off: Story = { name: 'off', args: { checked: false } }
export const WithANote: Story = { name: 'with a note', args: { note: '新しいリクエストが届いたら知らせます。' } }
export const Disabled: Story = { name: 'disabled', args: { disabled: true } }
