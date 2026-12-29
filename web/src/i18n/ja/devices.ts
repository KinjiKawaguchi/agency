// 全ページで使うブラウザとアプリのことば: このブラウザの登録の案内、新しいブラウザやアプリの名前、ホームノードのタイトル。
import type { Messages } from '../en'

export const devices: Messages['devices'] = {
  promptNone: 'このブラウザはまだ登録されていません。決めたり、コメントしたりするには、登録する必要があります。',
  promptAdd: 'このブラウザを登録',
  promptPending: 'このブラウザは登録を待っています。開いて、確認するコードを見てください。',
  promptSee: 'コードを見る',
  defaultLabel: 'ブラウザ',
  homeNodeTitle: 'ホームノード',
}
