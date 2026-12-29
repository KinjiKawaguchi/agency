import type { Meta, StoryObj } from '@storybook/react-vite'
import { RadioGroup, RadioGroupItem } from './radio-group'

function Looks({ disabled = false }: { disabled?: boolean }) {
  return (
    <RadioGroup aria-label="見た目" defaultValue="line" disabled={disabled}>
      <RadioGroupItem value="line" aria-label="下線" />
      <RadioGroupItem value="ink" aria-label="黒" />
    </RadioGroup>
  )
}

const meta = { title: 'Parts/Radio group', component: Looks } satisfies Meta<typeof Looks>

export default meta
type Story = StoryObj<typeof meta>

export const Usual: Story = { name: 'usual' }
export const Disabled: Story = { name: 'disabled', args: { disabled: true } }
