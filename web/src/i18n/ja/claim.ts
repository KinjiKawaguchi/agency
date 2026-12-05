// Claiming a seat from a link.
import type { Messages } from '../en'

export const claim: Messages['claim'] = {
  brand: 'Agency',
  title: '招待を受ける',
  working: 'このブラウザの鍵を作って、招待を受けています…',
  noCode: 'このページには、送られたリンクが必要です。そのリンクを開き直してください。',
  unsupported: 'このブラウザは、決定に署名する鍵を作れません。https で、新しい Chrome、Edge、Firefox、Safari を使ってください。',
  keyFailed: (reason) => `このブラウザの鍵を作れませんでした: ${reason}`,
  waitingTitle: 'このコードを、招いた人に伝えてください',
  waitingSeat: (seat, org) => [{ strong: org }, ' の「', { strong: seat }, '」を受け取ります'],
  waitingGoesOn: '確認が済むと、このページは自動で先に進みます',
  codeLabel: 'このブラウザの照合コード',
  compare: '相手の画面のコードと 1 文字でも違うときは、先に進まず、このページを閉じて、その人に知らせてください。',
  inTitle: '受け取りました',
  inLead: (seat, org) => [{ strong: org }, ' の「', { strong: seat }, '」を受け取りました。あなたの決定は、このブラウザの鍵で署名されます。'],
  toDesk: 'インボックスを開く',
  problems: {
    unknown: 'このリンクは正しくないか、すでに使われています。招いた人に、新しいリンクを頼んでください。',
    expired: 'このリンクは期限が切れました。招いた人に、新しいリンクを頼んでください。',
    'other-email': 'このリンクは、別のアドレス用です。サインアウトして、リンクが送られたアドレスでサインインしてください。',
    taken: 'この招待か、このブラウザの鍵は、すでに使われています。招いた人に聞いてください。',
    mismatch: 'ノードが持っている鍵は、このブラウザが作った鍵と違うため、コードを照らし合わせられません。ここで止めて、このページを閉じ、招いた人に知らせてください。',
    'signed-out': 'サインインが終わりました。読み込み直して、もう一度サインインしてください。',
    unreachable: 'ノードに接続できません。少し待って、もう一度試してください。',
    failed: (reason) => `招待を受けられませんでした: ${reason}`,
  },
  otherEmailWithoutSignOut: 'このリンクは、別のアドレス用です。リンクが送られたアドレスでサインインしてください。',
  signOut: 'サインアウト',
  tryAgain: 'もう一度試す',
  reload: '読み込み直す',
}
