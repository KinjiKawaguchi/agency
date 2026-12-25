import type { Meta, StoryObj } from '@storybook/react-vite'
import { useEffect, useState } from 'react'
import { readTrialsOf, useTrial, type LookOf } from '../lib/trials'
import { Choice } from './choice'

const options = [
  { value: 'auto', word: '自動' },
  { value: 'light', word: 'ライト' },
  { value: 'dark', word: 'ダーク' },
] as const
type Theme = (typeof options)[number]['value']

function Sample({ disabled, look }: { disabled?: boolean; look?: LookOf<'choice'> }) {
  const { setLook } = useTrial('choice')
  useEffect(() => {
    readTrialsOf('?trials=on')
    setLook(look ?? 'thumb')
  }, [look, setLook])
  const [value, setValue] = useState<Theme>('auto')
  return <Choice label="配色" options={options} value={value} onChange={setValue} disabled={disabled} />
}

const meta = { title: 'Parts/Choice', component: Sample } satisfies Meta<typeof Sample>

export default meta
type Story = StoryObj<typeof meta>

export const Thumb: Story = { name: 'thumb' }
export const Line: Story = { name: 'line', args: { look: 'line' } }
export const Ink: Story = { name: 'ink', args: { look: 'ink' } }
export const Ground: Story = { name: 'ground', args: { look: 'ground' } }
export const Joined: Story = { name: 'joined', args: { look: 'joined' } }
export const Apart: Story = { name: 'apart', args: { look: 'apart' } }
export const Disabled: Story = { name: 'disabled', args: { disabled: true } }
