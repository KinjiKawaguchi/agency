import { act, renderHook } from '@testing-library/react'
import { mayListen, useVoiceSettings } from './settings'

const KEY = 'agency.voice'
const kept = (): unknown => JSON.parse(window.localStorage.getItem(KEY) ?? 'null')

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
    expect(result.current.settings).toEqual({ isOff: false, language: undefined, maySend: false })
    expect(result.current.language).toBe('ja-JP')
    expect(renderHook(() => useVoiceSettings('en')).result.current.language).toBe('en-US')
  })

  it('is kept in the browser, and the language picked is the page’s no longer', () => {
    const { result } = renderHook(() => useVoiceSettings('en'))
    act(() => result.current.setLanguage('ja-JP'))
    act(() => result.current.agreeToSend())
    expect(kept()).toEqual({ isOff: false, language: 'ja-JP', maySend: true })
    expect(result.current.language).toBe('ja-JP')
    expect(renderHook(() => useVoiceSettings('en')).result.current.settings.maySend).toBe(true)
  })

  it('has one agreement for every language, which turns voice on, with the language it was asked for', () => {
    const { result } = renderHook(() => useVoiceSettings('en'))
    act(() => result.current.setOff(true))
    act(() => result.current.agreeToSend('ja-JP'))
    expect(kept()).toEqual({ isOff: false, language: 'ja-JP', maySend: true })
    act(() => result.current.setLanguage('en-US'))
    expect(kept()).toEqual({ isOff: false, language: 'en-US', maySend: true })
    expect(mayListen(false)).toBe('listen')
  })

  it('takes the agreement back when voice is turned off, and does not give it again when voice is turned on', () => {
    const { result } = renderHook(() => useVoiceSettings('en'))
    act(() => result.current.agreeToSend())
    act(() => result.current.setOff(true))
    expect(kept()).toEqual({ isOff: true, maySend: false })
    expect(mayListen(false)).toBe('off')
    expect(mayListen(true)).toBe('off')
    act(() => result.current.setOff(false))
    expect(kept()).toEqual({ isOff: false, maySend: false })
    expect(mayListen(false)).toBe('ask')
    expect(mayListen(true)).toBe('listen')
  })

  it.each([[['en-US']], [['ja-JP', 'en-US']]])('takes an agreement kept by language (%s) for none, and keeps it no longer', (agreedToSend) => {
    window.localStorage.setItem(KEY, JSON.stringify({ isOff: false, language: 'en-US', agreedToSend }))
    const { result } = renderHook(() => useVoiceSettings('en'))
    expect(result.current.settings).toEqual({ isOff: false, language: 'en-US', maySend: false })
    expect(mayListen(false)).toBe('ask')
    expect(kept()).toEqual({ isOff: false, language: 'en-US', maySend: false })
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
      window.localStorage.setItem(KEY, JSON.stringify({ isOff: false, language: 'ja-JP', maySend: true }))
      window.dispatchEvent(new StorageEvent('storage', { key: KEY }))
    })
    expect(result.current.settings).toEqual({ isOff: false, language: 'ja-JP', maySend: true })
  })

  it('reads what is not the shape of its own as nothing chosen, and takes no agreement from it', () => {
    window.localStorage.setItem(KEY, '{"isOff":"yes","language":"fr-FR","maySend":"yes"}')
    expect(renderHook(() => useVoiceSettings('en')).result.current.settings).toEqual({ isOff: false, language: undefined, maySend: false })
    window.localStorage.setItem(KEY, '{"isOff":true,"maySend":true}')
    expect(renderHook(() => useVoiceSettings('en')).result.current.settings).toEqual({ isOff: true, language: undefined, maySend: false })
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

  describe('in a browser whose storage is full', () => {
    const fill = () => vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('full', 'QuotaExceededError')
    })
    const elsewhere = (settings: object): void => {
      window.localStorage.setItem(KEY, JSON.stringify(settings))
      act(() => void window.dispatchEvent(new StorageEvent('storage', { key: KEY })))
    }
    // What this page holds for itself is dropped again: the next test starts from the storage.
    afterEach(() => {
      vi.restoreAllMocks()
      const { unmount } = renderHook(() => useVoiceSettings('en'))
      elsewhere({})
      unmount()
    })

    it('leaves no agreement behind when voice is turned off, so that the next page asks', () => {
      const { result } = renderHook(() => useVoiceSettings('en'))
      act(() => result.current.agreeToSend())
      expect(kept()).toMatchObject({ maySend: true })
      const full = fill()
      act(() => result.current.setOff(true))
      expect(full).toHaveBeenCalled()
      expect(result.current.settings.isOff).toBe(true)
      expect(mayListen(true)).toBe('off')
      // All that the next page has.
      expect(window.localStorage.getItem(KEY)).toBeNull()
    })

    it('sees what another tab turns off, though this page holds an agreement for itself', () => {
      const { result } = renderHook(() => useVoiceSettings('en'))
      const full = fill()
      act(() => result.current.agreeToSend())
      expect(mayListen(false)).toBe('listen')
      full.mockRestore()
      elsewhere({ isOff: true, maySend: false })
      expect(mayListen(false)).toBe('off')
      expect(result.current.settings.isOff).toBe(true)
    })
  })
})
