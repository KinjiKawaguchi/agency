import type { Messages } from '../en'

export const seatInvitation: Messages['seatInvitation'] = {
  title: '招待',
  how: '相手のメールアドレスを入れて、招待リンクを用意します。相手がリンクを開くと、「参加承認」に出ます。',
  none: 'まだ招待していません',
  waiting: '相手がリンクを開くのを待っています',
  replace: '新しく招待すると、このリンクは使えなくなります。',
  used: 'リンクが開かれました。参加承認を待っています',
  ended: '招待は終了しました',
  until: '期限',
  unread: '招待の状況を読み取れませんでした。',
  detailsUnread: 'この人の情報を読み取れませんでした。',
  asks: '聞かれること',
  undecided: 'まだ決まっていません',
  relays: '代理返答者',
  untilJoined: (seat) => `${seat}が参加するまで、代理で返答します。`,
  teamOwner: 'チームの既定の回答者',
  unknown: '不明なメンバー',
  approval: '変更には、アプリでの承認が必要です。',
}
