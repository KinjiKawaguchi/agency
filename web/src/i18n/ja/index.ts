import { unitBudgetEditor } from './unitBudgetEditor'
import { unitBudget } from './unitBudget'
// The Japanese catalog: the same `Messages` as the English one, one module per area.
import type { Messages } from '../en'
import { app, nav, settings, person, time, loading } from './shell'
import { overview } from './overview'
import { claim } from './claim'
import { notices } from './notices'
import { people } from './people'
import { org } from './org'
import { costs } from './costs'
import { devices } from './devices'
import { devicesPage } from './devicesPage'
import { settingsScreen } from './settingsScreen'
import { orgUnits } from './orgUnits'
import { unitState } from './unitState'
import { unitPerson } from './unitPerson'
import { unitTasks } from './unitTasks'
import { desk } from './desk'
import { members } from './members'
import { history } from './history'
import { tickets } from './tickets'
import { talk } from './talk'
import { chart } from './chart'
import { outcomes } from './outcomes'
import { unitResults } from './unitResults'
import { metrics } from './metrics'
import { evaluation } from './evaluation'
import { deviceCustody } from './deviceCustody'
import { live } from './live'
import { install } from './install'
import { icons } from './icons'

export const ja: Messages = {
  unitBudget,
  unitBudgetEditor,
  icons,
  app,
  nav,
  settings,
  person,
  time,
  overview,
  claim,
  notices,
  people,
  org,
  costs,
  devices,
  devicesPage,
  settingsScreen,
  orgUnits,
  unitState,
  unitPerson,
  unitTasks,
  desk,
  members,
  history,
  tickets,
  talk,
  chart,
  outcomes,
  unitResults,
  metrics,
  evaluation,
  deviceCustody,
  loading,
  live,
  install,
}
