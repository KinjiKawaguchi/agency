// What every page brings makes nothing of the browser's until a text is drawn.
it('makes what counts the characters for the first text, and once', async () => {
  const made = vi.fn()
  vi.stubGlobal('Intl', {
    Segmenter: new Proxy(Intl.Segmenter, {
      construct(target, given: never[]) {
        made()
        return Reflect.construct(target, given) as object
      },
    }),
  })
  const { peerText } = await import('./peerText')
  expect(made).not.toHaveBeenCalled()
  expect([peerText('one'), peerText('two')]).toEqual(['one', 'two'])
  expect(made).toHaveBeenCalledOnce()
  vi.unstubAllGlobals()
})
