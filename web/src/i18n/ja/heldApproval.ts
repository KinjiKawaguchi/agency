import type { Messages } from '../en'

export const heldApproval: Messages['heldApproval'] = {
  approve: 'ここで承認する',
  offer: 'このブラウザで、この変更を承認できます。このブラウザがこの変更だけの承認に署名し、組織の鍵を持つノードが組織の鍵で変更に署名します。',
  reading: '組織の鍵を持つノードから、変更を読んでいます…',
  notAdded: 'このブラウザはこの組織に登録されていないため、ここでは承認できません。',
  notFromHere: 'この変更は、このブラウザからは承認できません。',
  needsHardware: 'この変更の承認には、鍵をハードウェアに置くブラウザやアプリが必要です。iPhone か Android のアプリから承認してください。',
  sheetTitle: 'この変更を承認する',
  sheetLead: '組織の鍵を持つノードが持っているとおりの、この変更を承認します:',
  life: '承認は 1 回だけ、10 分以内に使われます。先に別の変更が署名されると、この承認は使われません。',
  confirm: '承認する',
  sending: '承認しています…',
  cancel: 'キャンセル',
  signed: (version, org) => `組織の鍵を持つノードが、変更を ${org} のバージョン ${version} として署名しました。`,
  refused: (reason) => `組織の鍵を持つノードは承認を受け付けませんでした:「${reason}」`,
  notTaken: '組織の鍵を持つノードは承認を受け付けませんでした。',
  busy: '組織の鍵を持つノードが、いま多くの承認を受けています。1 分ほどしてから、もう一度試してください。',
  failed: '組織の鍵を持つノードに問い合わせられませんでした。何も承認していません。',
  notKnown: '承認が届いたかどうか分かりません。署名待ちの変更を読み直してください。',
  cannotSign: 'このブラウザは承認に署名できません。鍵を読めないか、この組織に登録されていません。',
  retry: 'もう一度試す',
  fields: {
    kind: '変更', member: 'メンバー', label: '名前', device: 'ブラウザやアプリ', key: '鍵', keyCustody: '鍵の保管場所', team: 'エージェントのチーム', epic: 'プロジェクト', kpi: 'KPI', replaces: '置き換える KPI',
    unit: 'チーム', value: '値', by: '期日', weeklyBudgetUsd: '週次予算（米ドル）', after: '前のバージョン', changes: '変える内容', custody: 'エージェントに書けるブラウザやアプリ',
  },
  kinds: {
    addMember: 'メンバーの追加', addDevice: 'ブラウザやアプリの登録', removeDevice: 'ブラウザやアプリの登録解除', renameDevice: 'ブラウザやアプリの名前の変更', claimSeat: 'まだ参加していない人をメンバーにする', setAim: '狙いを決める',
    clearAim: '狙いを外す', setTarget: '目標を決める', clearTarget: '目標を外す', setUnitBudget: 'チームの週次予算を決める', clearUnitBudget: 'チームの週次予算を取り除く',
    unitChange: 'エージェントがチームで変えた内容', setTalkCustody: 'チームのエージェントに書けるブラウザやアプリ',
  },
}
