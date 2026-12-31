import type { Messages } from '../en'

export const orgPages: Messages['orgPages'] = {
  chart: '組織図',
  members: 'メンバー',
  history: '変更履歴',
  approvals: '参加承認',
  waiting: (count) => `${count} 件待っています`,
  toCheck: '確認が必要です',
  pages: '組織のページ',
  find: { by: (through) => `検索: ${through}`, none: '見つかりませんでした' },
}
