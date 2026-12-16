import Testing

@testable import AgencyModel

@Suite("What a request's page shows, and how many hung pages a run may have")
struct RequestPageStateTests {
    private let events: [RequestPageState.Event] = [.drawn, .hung, .couldNotLoad, .scriptsAreOff, .closed]

    @Test("a page is drawn only after the relay said it drew it, and it stays drawn when it says so again")
    func drawn() {
        #expect(RequestPageState.starting.after(.drawn) == .drawn)
        #expect(RequestPageState.drawn.after(.drawn) == .drawn)
        #expect(RequestPageState.starting.isDrawn == false)
        #expect(RequestPageState.drawn.isDrawn)
    }

    @Test("each way the page is let go puts the words in its place, from the start and from drawn, with its own reason")
    func letGo() {
        let reasons: [(RequestPageState.Event, RequestPageState.Reason)] = [(.hung, .hung), (.couldNotLoad, .couldNotLoad), (.scriptsAreOff, .scriptsAreOff), (.closed, .closed)]
        for (event, reason) in reasons {
            #expect(RequestPageState.starting.after(event) == .words(reason), "\(event) from the start")
            #expect(RequestPageState.drawn.after(event) == .words(reason), "\(event) from drawn")
        }
    }

    @Test("once the words stand in the page's place nothing brings the page back or changes the reason: a late word of a page that was let go is nothing")
    func wordsStay() {
        for reason in [RequestPageState.Reason.hung, .couldNotLoad, .scriptsAreOff, .closed] {
            for event in events { #expect(RequestPageState.words(reason).after(event) == .words(reason), "\(event) after \(reason)") }
        }
    }

    @Test("a cap of two lets two hung pages through and stops the third; a cap of none stops nothing")
    func cap() {
        var cap = PageHangCap(limit: 2)
        #expect(cap.allowsScripts)
        cap = cap.afterAHang()
        #expect(cap.hung == 1 && cap.allowsScripts)
        cap = cap.afterAHang()
        #expect(cap.hung == 2 && !cap.allowsScripts, "after two hung pages scripts stay off")
        #expect(!cap.afterAHang().allowsScripts, "and stay off")
        var unlimited = PageHangCap(limit: nil)
        for _ in 0..<50 { unlimited = unlimited.afterAHang() }
        #expect(unlimited.allowsScripts && unlimited.hung == 50)
    }

    @Test("a cap of zero never lets a page run scripts, and a cap of one stops after the first hang")
    func smallCaps() {
        #expect(!PageHangCap(limit: 0).allowsScripts)
        #expect(PageHangCap(limit: 1).allowsScripts && !PageHangCap(limit: 1).afterAHang().allowsScripts)
    }

    @Test("this system's cap is two on a Mac and none on an iPhone")
    func thisSystem() {
        #if os(macOS)
        #expect(PageHangCap.forThisSystem.limit == 2)
        #elseif os(iOS)
        #expect(PageHangCap.forThisSystem.limit == nil)
        #endif
        #expect(PageHangCap.forThisSystem.hung == 0)
    }
}

@Suite("Whether a page's view is shown")
struct PageShownTests {
    @Test("nothing is shown before the window says so, and it takes both the window and the app")
    func both() {
        #expect(!PageShown().isShown)
        #expect(PageShown().windowIs(shown: true).isShown)
        #expect(!PageShown().windowIs(shown: true).appIs(active: false).isShown, "the window is shown and the app is not active: not shown")
        #expect(!PageShown().appIs(active: true).isShown, "the app is active and the window is not shown: not shown")
        #expect(PageShown().windowIs(shown: true).appIs(active: false).appIs(active: true).isShown)
    }

    @Test("each change keeps the other input")
    func keeps() {
        let shown = PageShown(windowIsShown: true, appIsActive: true)
        #expect(shown.appIs(active: false).windowIsShown)
        #expect(shown.windowIs(shown: false).appIsActive)
        let inactive = PageShown(windowIsShown: false, appIsActive: false)
        #expect(!inactive.windowIs(shown: true).appIsActive, "a window that is shown again does not make an inactive app active")
        #expect(inactive.appIs(active: true).windowIsShown == false)
    }
}
