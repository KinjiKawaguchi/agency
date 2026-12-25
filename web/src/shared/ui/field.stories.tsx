import type { Meta, StoryObj } from '@storybook/react-vite'
import { Field, FieldDescription, FieldError, FieldLabel } from './field'
import { Input } from './input'

const meta = { title: 'Parts/Field', component: Field, args: { className: 'max-w-sm' } } satisfies Meta<typeof Field>

export default meta
type Story = StoryObj<typeof meta>

export const WithInput: Story = {
  name: 'one line',
  args: {
    children: (
      <>
        <FieldLabel htmlFor="name">名前</FieldLabel>
        <Input id="name" defaultValue="aliceのスマホ" />
        <FieldDescription>署名の記録に、この名前で出ます。</FieldDescription>
      </>
    ),
  },
}
export const Failed: Story = {
  name: 'with an error',
  args: {
    'data-invalid': true,
    children: (
      <>
        <FieldLabel htmlFor="name">名前</FieldLabel>
        <Input id="name" aria-invalid aria-describedby="name-error" />
        <FieldError id="name-error">名前を入れてください。</FieldError>
      </>
    ),
  } as Story['args'],
}
export const Disabled: Story = {
  name: 'disabled',
  args: {
    'data-disabled': true,
    children: (
      <>
        <FieldLabel htmlFor="name">名前</FieldLabel>
        <Input id="name" defaultValue="aliceのスマホ" disabled />
      </>
    ),
  } as Story['args'],
}
