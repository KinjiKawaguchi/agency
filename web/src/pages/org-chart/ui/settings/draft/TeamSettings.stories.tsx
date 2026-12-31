import { Suspense, useState } from 'react'
import type { Meta, StoryObj } from '@storybook/react-vite'
import { I18nProvider } from '@/i18n'
import type { OrgChange } from '../../../model/draft'
import { ToastProvider } from '@/shared/Toasts'
import { TeamSettings } from './lazy'
import type { TeamSettingsProps } from './useTeamDraft'

export const at = '2026-12-26T12:00:00Z'

export function example(locale: 'ja' | 'en'): TeamSettingsProps['base'] {
  const mac = 'https://mac.example'
  const server = 'https://server.example'
  return {
    digest: 'previous',
    definition: {
      org: 'acme', label: 'Acme', version: 4, prev: 'earlier', shape: 2, at,
      root: { account: 'root', publicKey: 'sample', agentDelegations: [{
        unit: 'app', agent: 'lead', publicKey: 'example', units: [], agents: [], externals: [],
        weeklyBudgetCeilingUsd: 80, until: '2027-03-31T12:00:00Z',
      }] },
      units: [
        { id: 'product', label: locale === 'ja' ? 'プロダクト' : 'Product' },
        { id: 'app', label: 'App', parent: 'product', head: 'lead', team: { node: mac, owner: 'alice', talk: { custody: ['hardware', 'browser'] } } },
        { id: 'web', label: 'Web', parent: 'product', team: { node: server } },
        { id: 'empty', label: 'Lab' },
      ],
      nodes: [{ label: 'Mac', origin: mac }, { label: locale === 'ja' ? 'サーバー' : 'Server', origin: server }],
      agents: [
        { id: 'lead', label: 'Lead', unit: 'app' },
        { id: 'designer', label: 'Designer', unit: 'app' },
        { id: 'builder', label: 'Builder', unit: 'app' },
        { id: 'writer', label: 'Writer', unit: 'web' },
      ],
      people: [{ id: 'alice', label: 'Alice', account: 'alice', department: null, role: 'member' }],
      departments: [], teams: [], revoked: [],
    },
  }
}

function Page({ locale }: { locale: 'ja' | 'en' }) {
  const [changes, setChanges] = useState<readonly OrgChange[]>([]) // stand-in-ok(device): edits in this story
  const [open, setOpen] = useState(true)
  return <I18nProvider initial={locale}>
    <ToastProvider>
      <div style={{ height: '100dvh' }}>
        <Suspense fallback={null}>
          {open && <TeamSettings base={example(locale)} at={at} unit="app" changes={changes}
            onChange={setChanges} onClose={() => setOpen(false)} />}
        </Suspense>
      </div>
    </ToastProvider>
  </I18nProvider>
}

export default { title: 'Organization/Team settings', component: Page, parameters: { layout: 'fullscreen' }, excludeStories: ['at', 'example'] } satisfies Meta<typeof Page>
export const Japanese: StoryObj<typeof Page> = { args: { locale: 'ja' } }
export const English: StoryObj<typeof Page> = { args: { locale: 'en' } }
