import type { Meta, StoryObj } from '@storybook/react-vite'
import { useState } from 'react'
import { PlainButton } from './plain-button'
import { PlainDialog } from './plain-dialog'

const Shown = ({ size = 'default' }: { size?: 'default' | 'wide' }) => {
  const [isOpen, setOpen] = useState(true)
  return (
    <div className="min-h-80">
      <PlainButton look="outline" onClick={() => setOpen(true)}>
        目標を追加
      </PlainButton>
      {isOpen ? (
        <PlainDialog title="目標を追加" size={size} onLeave={() => setOpen(false)}>
          <p>どの数字に目標を決めるかを選びます。</p>
          <PlainButton look="primaryLarge" onClick={() => setOpen(false)}>
            保存
          </PlainButton>
        </PlainDialog>
      ) : null}
    </div>
  )
}

const meta = { title: 'Parts/Plain dialog', component: Shown } satisfies Meta<typeof Shown>

export default meta
type Story = StoryObj<typeof meta>

export const Open: Story = { name: 'open' }
export const Wide: Story = { name: 'wide', args: { size: 'wide' } }
