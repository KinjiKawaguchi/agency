import type { Meta, StoryObj } from '@storybook/react-vite'
import { useState } from 'react'
import { Icon } from '../../icons/Icon'
import type { IconName } from '../../icons/names'
import { Sidebar, SidebarContent, SidebarHeader, SidebarMenu, SidebarMenuBadge, SidebarMenuButton, SidebarMenuItem, SidebarMenuWord, SidebarProvider, SidebarTrigger } from './sidebar'
import { SidebarMenuSub, SidebarMenuSubButton, SidebarMenuSubItem } from './sidebar-sub'

const ENTRIES: readonly { icon: IconName; word: string; count?: number; rows?: readonly string[] }[] = [
  { icon: 'inbox', word: 'インボックス', count: 3, rows: ['新しい画面の色を決める', '公開の日を決める', '予算を月2万円にする'] },
  { icon: 'chat', word: 'チャット', count: 12, rows: ['bob', 'carol'] },
  { icon: 'org', word: '組織' },
  { icon: 'settings', word: '設定' },
]

function Kept({ isOpen: first }: { isOpen: boolean }) {
  const [isOpen, setOpen] = useState(first)
  const [current, setCurrent] = useState(ENTRIES[0]?.word)
  const word = isOpen ? 'メニューをたたむ' : 'メニューを開く'
  return (
    <SidebarProvider open={isOpen} onOpenChange={setOpen}>
      <Sidebar>
        <SidebarHeader>
          <SidebarTrigger aria-label={word} title={word}>
            <Icon name="dock" />
          </SidebarTrigger>
          <SidebarMenuWord>Agency</SidebarMenuWord>
        </SidebarHeader>
        <SidebarContent>
          <SidebarMenu>
            {ENTRIES.map((entry) => (
              <SidebarMenuItem key={entry.word}>
                <SidebarMenuButton isActive={entry.word === current} title={entry.word} onClick={() => setCurrent(entry.word)}>
                  <Icon name={entry.icon} />
                  <SidebarMenuWord>{entry.word}</SidebarMenuWord>
                </SidebarMenuButton>
                {entry.count !== undefined && <SidebarMenuBadge>{entry.count}</SidebarMenuBadge>}
                {entry.rows !== undefined && (
                  <SidebarMenuSub aria-label={entry.word}>
                    {entry.rows.map((row) => (
                      <SidebarMenuSubItem key={row}>
                        <SidebarMenuSubButton isActive={row === current} title={row} onClick={() => setCurrent(row)}>
                          <span className="truncate">{row}</span>
                        </SidebarMenuSubButton>
                      </SidebarMenuSubItem>
                    ))}
                  </SidebarMenuSub>
                )}
              </SidebarMenuItem>
            ))}
          </SidebarMenu>
        </SidebarContent>
      </Sidebar>
    </SidebarProvider>
  )
}

const meta = { title: 'Parts/Sidebar', component: Kept, args: { isOpen: true }, parameters: { layout: 'fullscreen' } } satisfies Meta<typeof Kept>

export default meta
type Story = StoryObj<typeof meta>

export const Open: Story = { name: 'open' }
export const Folded: Story = { name: 'folded', args: { isOpen: false } }
