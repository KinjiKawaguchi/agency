// 全ページで使う端末のことば: この端末の追加の案内、新しい端末の名前、ホームノードのタイトル。
import type { Messages } from '../en'

export const devices: Messages['devices'] = {
  promptNone: 'この端末はまだ追加されていません。決めたり、コメントしたりするには、追加する必要があります。',
  promptAdd: 'この端末を追加',
  promptPending: 'この端末は追加を待っています。開いて、確認するコードを見てください。',
  promptSee: 'コードを見る',
  defaultLabel: 'ブラウザ',
  homeNodeTitle: 'ホームノード',
}
