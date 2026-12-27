import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './app/App'
import { stylesheetsAgain } from './app/stylesheetsAgain'
import { registerServiceWorker } from './pwa/register'
import './theme/tokens.css'
import './theme/base.css'

registerServiceWorker()

const root = document.getElementById('root')
if (root === null) throw new Error('Missing #root element')
const draw = (): void =>
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  )
const styles = stylesheetsAgain()
if (styles === undefined) draw()
else void styles.then(draw)
