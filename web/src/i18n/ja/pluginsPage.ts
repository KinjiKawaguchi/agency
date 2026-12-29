import type { Messages } from '../en'

export const pluginsPage: Messages['pluginsPage'] = {
  title: 'このノードのプラグイン',
  about:
    'オンにすると、チームの目標を追加するときに、プラグインが読む数字を選べます。オフにしても、使っているチームと設定は残ります。新しいプラグインは、ノードを動かしているマシンの設定ファイルに書き足すと、ここに出ます。',
  aboutOne: (plugin) => `${plugin}の説明`,
  none: 'プラグインはありません',
  key: { isSet: '設定済み', notSet: '未設定', howTo: (key) => `${key}の設定方法`, steps: 'ノードを動かしているマシンの環境変数に入れて、ノードを再起動します。値は画面に表示されません。' },
  broken: '決まりを守れていません',
}
