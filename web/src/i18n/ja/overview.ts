// The overview screen.
import type { Messages } from '../en'

export const overview: Messages['overview'] = {
  title: 'チームの状況',
  lead: (requests, teams) => (requests === 0 ? 'あなたを待っているリクエストは、どのチームにもありません。' : `${teams} チームで、${requests} 件のリクエストがあなたを待っています。`),
  working: (working, total) => `メンバー ${total} 人のうち ${working} 人が作業中`,
  tags: { mine: 'あなたの返信待ち', stuck: '止まっている', idle: '動いていない', failed: '読み込めません' },
  blocked: (count) => `止まっている項目 ${count} 件`,
  usage: (amount) => `今週 ${amount} (API 換算)`,
  neverRead: (reason) => `まだ読めていません: ${reason}`,
  loadFailed: (reason) => `このチームを読み込めませんでした: ${reason}`,
  funding: '利用上限',
}
