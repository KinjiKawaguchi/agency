import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './app/App'
import { askForInbox } from './app/inboxAhead'
import { startOfApp } from './app/readAhead'
import { fetchPageIcons } from './icons/pageIcons'
import { stylesheetsAgain } from './app/stylesheetsAgain'
import { registerServiceWorker } from './app/pwa/register'
import './theme/tokens.css'
import './theme/base.css'

registerServiceWorker()
// Before anything adds a stylesheet to the page: one that is only on its way looks like one that failed, and would be asked for again in its place, with nobody told when it comes.
const styles = stylesheetsAgain()
askForInbox()
const start = startOfApp(window.location.pathname)
// Every page draws some: a fetch that fails is not told here, as the page asks again when it is opened.
void fetchPageIcons().catch(() => undefined)

const root = document.getElementById('root')
if (root === null) throw new Error('Missing #root element')
const draw = (): void =>
  createRoot(root).render(
    <StrictMode>
      <App {...start} />
    </StrictMode>,
  )
if (styles === undefined) draw()
else void styles.then(draw)
