import type { Messages } from '../en'
export const teamTalk: Messages['teamTalk'] = {
  title: 'エージェントに書けるブラウザやアプリ',
  orgSaysNothing: '組織はまだ決めていません。チームのノードの設定に従います。',
  hardwareOnly: '鍵をハードウェアに置くブラウザやアプリだけ。',
  browsersToo: '鍵をハードウェアに置くアプリに加えて、ブラウザからも。',
  letBrowsers: 'ブラウザからも書けるようにする',
  onlyHardware: 'ハードウェアだけにする',
  browserCaution: 'あなたのブラウザと同じマシンでエージェントが動いているときは、ブラウザを許可しないでください。そのマシンのプログラムは、ブラウザの鍵を読めることがあります。',
  waitingBrowsers: '組織の鍵の署名を待っています。署名されると、ブラウザからも書けます。',
  waitingHardware: '組織の鍵の署名を待っています。署名されると、ハードウェアからだけになります。',
  signOn: '署名するには、組織の鍵を持つノードで次を実行してください（あなたの確認を求めます）:',
  copy: 'コピー',
  copied: 'コピーしました。',
  refused: reason => `変更できませんでした: ${reason}`,
  busy: 'ノードが混み合っています。少しして、もう一度試してください。',
}
