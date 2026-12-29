import type { Meta, StoryObj } from '@storybook/react-vite'
import { useState } from 'react'
import { Button } from './button'
import { ConfirmDialog } from './confirm-dialog'

const Asked = ({ isPending = false, problem }: { isPending?: boolean; problem?: string }) => {
  const [isOpen, setOpen] = useState(true)
  return (
    <div className="min-h-80">
      <Button variant="outline" onClick={() => setOpen(true)}>
        登録を解除
      </Button>
      <ConfirmDialog isOpen={isOpen} onClose={() => setOpen(false)} title="「aliceのスマホ」の登録を解除しますか" words={{ confirm: '登録を解除', cancel: 'やめる', pending: '解除しています' }} onConfirm={() => setOpen(false)} isPending={isPending} problem={problem}>
        このスマホでは、もう署名できなくなります。元に戻すには、登録からやり直します。
      </ConfirmDialog>
    </div>
  )
}

const meta = { title: 'Parts/ConfirmDialog', component: Asked } satisfies Meta<typeof Asked>

export default meta
type Story = StoryObj<typeof meta>

export const Open: Story = { name: 'open' }
export const Pending: Story = { name: 'while it is carried out', args: { isPending: true } }
export const Failed: Story = { name: 'when it failed', args: { problem: 'ノードにつながらなかったため、登録を解除できませんでした。' } }
