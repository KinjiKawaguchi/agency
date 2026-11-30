// 全ページで使うブラウザとアプリのことば: このブラウザの追加の案内、新しいブラウザやアプリの名前、ホームノードのタイトル。
import type { Messages } from '../en'

export const devices: Messages['devices'] = {
  promptNone: 'このブラウザはまだ追加されていません。決めたり、コメントしたりするには、追加する必要があります。',
  promptAdd: 'このブラウザを追加',
  promptPending: 'このブラウザは追加を待っています。開いて、確認するコードを見てください。',
  promptSee: 'コードを見る',
  defaultLabel: 'ブラウザ',
  homeNodeTitle: 'ホームノード',
}
