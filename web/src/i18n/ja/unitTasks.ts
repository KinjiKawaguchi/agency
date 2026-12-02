// 単位のページのタスクタブ（組織画面、モック v24）: 単位のタスクとプロジェクトの一覧。言葉は、オーナーのモックと docs/glossary.md に従う。
import type { Messages } from '../en'

export const unitTasks: Messages['unitTasks'] = {
  what: 'タスク',
  loading: 'タスクを読み込み中です。',
  switchLabel: 'タスクかプロジェクトか',
  tasks: (count) => `タスク ${count}`,
  projects: (count) => `プロジェクト ${count}`,
  filters: {
    label: '絞り込み',
    priority: '優先度',
    assignee: '担当',
    project: 'プロジェクト',
    all: 'すべて',
    unassigned: '担当なし',
    noProject: 'プロジェクトなし',
    remove: '条件を外す',
  },
  states: { backlog: 'バックログ', next: '次にやる', inProgress: '作業中', release: 'リリース待ち', done: '完了', unknown: 'このページが知らない状態' },
  priorities: { highest: '最優先', high: '高', medium: '中', low: '低', deferred: '後回し', none: 'なし' },
  priorityOf: (name) => `優先度 ${name}`,
  group: {
    fold: (state, count) => `${state}、${count}`,
    more: (rest) => `さらに ${rest} 件`,
  },
  row: {
    team: (name) => `チーム ${name}`,
    pullRequest: (number) => `PR ${number}`,
    unassigned: '担当なし',
  },
  list: (state) => `${state}のタスク`,
  projectHeads: { project: 'プロジェクト', owner: '優先度・責任者', done: '完了したタスク' },
  progress: (done, total) => `${done} / ${total}`,
  progressOf: (title) => `${title}の完了したタスク`,
  empty: { title: 'この単位には、タスクがありません', text: 'チームのボードにタスクができると、ここに並びます。' },
  noTeam: { title: 'この単位を動かすチームがありません', text: 'タスクはチームのボードから来ますが、この単位とその下の単位を動かすチームがありません。' },
  noMatch: { text: '条件に合うタスクはありません。', remove: '条件を外す' },
  teamsMissing: 'これらのチームのタスクは、ここにありません:',
  missing: (team, reason) => `${team}: ${reason}`,
  notNamed: 'タスクがあるかどうかを、ノードが答えていません',
}
