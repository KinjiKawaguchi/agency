import type { Messages } from '../en'

export const orgPages: Messages['orgPages'] = {
  chart: '組織図',
  members: 'メンバー',
  pages: '組織のページ',
  find: { by: (through) => `検索: ${through}`, none: '見つかりませんでした。' },
}
