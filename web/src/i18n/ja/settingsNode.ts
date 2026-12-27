import type { Messages } from '../en'

export const settingsNode: Messages['settingsNode'] = {
  inUse: '使用中',
  versionUnread: 'バージョンを読み込めません',
  rename: 'このホームノードの名前を変える',
  name: '名前',
  save: '保存',
  cancel: 'キャンセル',
  fromNode: 'ノードの設定',
  whyKeptTitle: (label) => `${label}を一覧から外せない理由`,
  whyKept: 'ホームノードの設定で決められているため、ここからは外せません。',
  remove: '一覧から外す',
  removeNamed: (label) => `${label}を一覧から外す`,
  add: 'ホームノードを追加',
  addAbout: 'ホームノードを追加すると',
  addWhat: 'ほかのホームノードを、この一覧から開けるようになります。サインインと署名の登録は、ホームノードごとに別です。',
  address: 'アドレス',
  nameIfAny: '名前（任意）',
  addNow: '追加する',
  problems: {
    empty: 'ホームノードのアドレスを入力してください。',
    'not-an-address': 'アドレスではありません。https://agency.example.com の形で入力してください。',
    'needs-https': 'httpsから始まるアドレスを入力してください。httpは、このマシンのノードでだけ使えます。',
    'has-credentials': '名前やパスワードを含めずに入力してください。',
  },
}
