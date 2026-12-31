import { Suspense, useState } from 'react'
import type { Meta, StoryObj } from '@storybook/react-vite'
import { I18nProvider } from '@/i18n'
import type { OrgChange } from '../../../model/draft'
import { ToastProvider } from '@/shared/Toasts'
import { at, example } from './TeamSettings.stories'
import { AgentSettings } from './lazy'

export function agentExample(locale: 'en' | 'ja') {
  const base = example(locale)
  const settings = {
    job: locale === 'ja' ? 'テックリード' : 'Technical lead',
    runsOn: { product: 'claude-code', model: 'example-v2', effort: 'high' },
    brief: locale === 'ja' ? 'チームのタスクを割り振り、出てきた変更を確認する。' : 'Assign tasks to the team and review the changes.',
  }
  const agents = base.definition.agents?.map((one) => one.id === 'lead' ? { ...one, ...settings } : one)
  return { ...base, definition: { ...base.definition, agents } }
}

function Page({ locale, agent }: { locale: 'ja' | 'en'; agent: string }) {
  const [changes, setChanges] = useState<readonly OrgChange[]>([]) // stand-in-ok(device): edits in this story
  return (
    <I18nProvider initial={locale}>
      <ToastProvider>
        <Suspense fallback={null}>
          <AgentSettings base={agentExample(locale)} at={at} agent={agent} changes={changes} onChange={setChanges} />
        </Suspense>
      </ToastProvider>
    </I18nProvider>
  )
}

export default { title: 'Organization/Agent settings', component: Page, excludeStories: ['agentExample'] } satisfies Meta<typeof Page>
export const Japanese: StoryObj<typeof Page> = { args: { locale: 'ja', agent: 'lead' } }
export const English: StoryObj<typeof Page> = { args: { locale: 'en', agent: 'lead' } }
export const NodeChoice: StoryObj<typeof Page> = { args: { locale: 'ja', agent: 'builder' } }
