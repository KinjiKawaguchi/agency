import { render, screen, within } from '@testing-library/react'
import { useEffect } from 'react'
import vectors from '../../../../../../testdata/settings-approval.vectors.json' with { type: 'json' }
import type { OrgDefinition } from '@/api/clientApi'
import { I18nProvider } from '@/i18n'
import type { OrgChange } from '@/rootchange/draft'
import { Changes } from './Changes'
import { Context, useLocalDraft } from './localDraft'

const base = { definition: vectors.definition as OrgDefinition, digest: 'a'.repeat(64) }
const edits = vectors.cases.at(-1)!.changes as OrgChange[]

function Example() {
  const draft = useLocalDraft(base)
  useEffect(() => { draft.update(edits) }, [])
  return <Context value={draft}><Changes close={undefined} browser /></Context>
}

it('groups each setting with the affected team, names a deleted team and describes the work after approval', () => {
  render(<I18nProvider initial="en"><Example /></I18nProvider>)
  const group = (name: string) => within(screen.getByRole('heading', { name }).closest('section')!)
  expect(group('制作').getAllByRole('listitem')).toHaveLength(4)
  expect(group('制作').getByText(/End the delegation to Lead/)).toBeInTheDocument()
  expect(group('Ops').getAllByRole('listitem')).toHaveLength(2)
  expect(group('Ops').getByText(/End the delegation to Runner/)).toBeInTheDocument()
  expect(group('Ops').getByText(/Change the job of Runner/)).toBeInTheDocument()
  expect(group('Empty').getByText(/Delete the empty team/)).toBeInTheDocument()
  const after = group('After approval')
  expect(after.getByText('Start the agents of 制作 on https://b.example.')).toBeInTheDocument()
  expect(after.getByText('The new job takes effect the next time Runner starts.')).toBeInTheDocument()
})
