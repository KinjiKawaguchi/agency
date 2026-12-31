import type { Messages } from '../en'

export const chartEdit: Messages['chartEdit'] = {
  doneSettings: '組織図に戻る',
  add: '追加', addTo: (name) => `${name}に追加`, team: 'サブチーム', teamName: 'チームの名前',
  seat: 'メンバー', seatName: '名前か役割', seatHint: '変更を承認すると、「未参加」として組織図に出ます。そこから、本人に招待リンクを送れます。',
  agent: 'エージェント', name: '名前', job: '担当', jobHint: 'レビュー', product: '製品', model: 'モデル', effort: '推論の強さ', brief: '指示書', unset: '未設定',
  head: '責任者', also: 'ほかのチームからの兼務もできます', choose: '選ぶ',
  teamChanges: (name) => `${name}の所属先か責任者を変える`,
  move: (name) => `${name}を移動`, place: '移動先', drag: 'ドラッグで移動、または移動先を選ぶ',
  remove: (name) => `${name}をチームから外す`, restore: (name) => `${name}を戻す`,
  undo: (name) => `${name}の変更を取り消す`, undoAdd: (name) => `${name}の追加を取り消す`,
  rename: (name) => `${name}の名前を変える`, change: '変更',
  takenTeam: '同じ名前のチームがあります', takenMember: '同じ名前のメンバーがいます',
  invalid: '表示できる文字で、1行80文字以内で入力してください。', failed: '下書きに反映できませんでした。名前と所属先を確認してください。',
  unavailable: 'ノードから編集に必要な組織の情報を取得できませんでした。', again: 'もう一度試す',
  changed: '変更あり', moved: '移動', added: '追加', count: (n) => `変更 ${n}件`,
  check: '確認する', hardware: '承認には、ハードウェアで保管する鍵が必要な場合があります。',
  discardTitle: '変更を破棄しますか？', discard: '破棄する', keep: '編集を続ける',
  unsaved: '変更はこのブラウザにだけ残っています。ここを離れると失われます。',
  stale: '組織が変わりました。変更がある場合は「確認する」から下書きを作り直せます。',
  conflict: (what) => `先に次の変更を取り消してください。${what}`,
}
