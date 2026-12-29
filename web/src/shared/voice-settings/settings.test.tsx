import { act, renderHook } from '@testing-library/react'
import { useVoiceSettings } from './settings'

const KEY = 'agency.voice'

describe('what the owner chose about voice', () => {
  beforeEach(() => window.localStorage.clear())
  afterEach(() => {
    vi.restoreAllMocks()
    // A browser that keeps nothing leaves the choice held in the module until a write that works: this is that write, so no test starts with what another held.
    const { result } = renderHook(() => useVoiceSettings('en'))
    act(() => result.current.setOff(false))
  })

  it('is on, in the page’s language, with nothing agreed to, when nothing was kept', () => {
    const { result } = renderHook(() => useVoiceSettings('ja'))
    expect(result.current.settings).toEqual({ isOff: false, language: undefined, agreedToSend: [] })
    expect(result.current.language).toBe('ja-JP')
    expect(renderHook(() => useVoiceSettings('en')).result.current.language).toBe('en-US')
  })

  it('is kept in the browser, and the language picked is the page’s no longer', () => {
    const { result } = renderHook(() => useVoiceSettings('en'))
    act(() => result.current.setLanguage('ja-JP'))
    act(() => result.current.setOff(true))
    act(() => result.current.agreeToSend('ja-JP'))
    act(() => result.current.agreeToSend('ja-JP'))
    expect(JSON.parse(window.localStorage.getItem(KEY) ?? 'null')).toEqual({ isOff: true, language: 'ja-JP', agreedToSend: ['ja-JP'] })
    expect(result.current.language).toBe('ja-JP')
    expect(renderHook(() => useVoiceSettings('en')).result.current.settings.isOff).toBe(true)
  })

  it('changes in every part of the page that shows it, at once', () => {
    const first = renderHook(() => useVoiceSettings('en'))
    const second = renderHook(() => useVoiceSettings('en'))
    act(() => first.result.current.setOff(true))
    expect(second.result.current.settings.isOff).toBe(true)
  })

  it('follows a change made in another tab of the browser', () => {
    const { result } = renderHook(() => useVoiceSettings('en'))
    act(() => {
      window.localStorage.setItem(KEY, JSON.stringify({ isOff: true, language: 'en-US', agreedToSend: ['en-US'] }))
      window.dispatchEvent(new StorageEvent('storage', { key: KEY }))
    })
    expect(result.current.settings).toEqual({ isOff: true, language: 'en-US', agreedToSend: ['en-US'] })
  })

  it('reads what is not the shape of its own as nothing chosen, and keeps only the languages it knows', () => {
    window.localStorage.setItem(KEY, '{"isOff":"yes","language":"fr-FR","agreedToSend":["en-US","fr-FR"]}')
    expect(renderHook(() => useVoiceSettings('en')).result.current.settings).toEqual({ isOff: false, language: undefined, agreedToSend: ['en-US'] })
    window.localStorage.setItem(KEY, 'not json')
    expect(renderHook(() => useVoiceSettings('en')).result.current.settings.isOff).toBe(false)
  })

  it('holds the choice for the page when the browser keeps nothing, and forgets it with the page', () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('blocked')
    })
    const { result } = renderHook(() => useVoiceSettings('en'))
    act(() => result.current.setOff(true))
    expect(result.current.settings.isOff).toBe(true)
    expect(window.localStorage.getItem(KEY)).toBeNull()
  })
})
