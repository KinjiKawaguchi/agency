// 設定の「開発者」のページ。言葉はオーナーの言葉の表（docs/glossary.md）に従う。
import type { Messages } from '../en'

export const settingsDeveloper: Messages['settingsDeveloper'] = {
  use: '開発者機能を有効にする',
  onlyHere: 'このブラウザだけに効きます。オフにすると、試した見た目も元に戻ります。',
  showLatency: 'レイテンシを表示する',
  latencyNote: 'オンにすると、メニューに「レイテンシ」が増えます。',
  choice: '1つを選ぶボタンの見た目',
  looks: { thumb: '白いつまみ', line: '下線', ink: '黒いつまみ', ground: '灰色の地だけ', joined: 'つながった枠', apart: '離れた丸' },
  periods: { day: '1日', week: '7日', month: '30日' },
}
