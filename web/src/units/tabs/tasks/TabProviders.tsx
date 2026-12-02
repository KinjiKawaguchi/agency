import { QueryClientProvider } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import type { ApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { createQueryClient } from '../../../app/queryClient'
import { KeyStoreProvider } from '../../../device/context'
import { DeviceKeyProvider } from '../../../device/useDeviceKey'
import { I18nProvider } from '../../../i18n'
import { OutboxProvider } from '../../../outbox/OutboxProvider'
import { SignInExpiredProvider } from '../../../shared/SignInExpired'
import { ToastProvider } from '../../../shared/Toasts'
import { testKeyStore } from '../../../test/testDevice'

/** What a tab of a unit's page needs around it, as the app gives it: the words, the reads, this device's key, the toasts and the sending outbox. For the tab's tests. */
export function TabProviders({ client, locale = 'en', children }: { client: ApiClient; locale?: 'en' | 'ja'; children: ReactNode }) {
  return (
    <I18nProvider initial={locale}>
      <QueryClientProvider client={createQueryClient([0, 0])}>
        <ApiProvider client={client}>
          <SignInExpiredProvider>
            <KeyStoreProvider store={testKeyStore()}>
              <DeviceKeyProvider>
                <ToastProvider>
                  <OutboxProvider>{children}</OutboxProvider>
                </ToastProvider>
              </DeviceKeyProvider>
            </KeyStoreProvider>
          </SignInExpiredProvider>
        </ApiProvider>
      </QueryClientProvider>
    </I18nProvider>
  )
}
