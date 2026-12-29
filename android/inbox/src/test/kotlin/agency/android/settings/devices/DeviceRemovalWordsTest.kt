package agency.android.settings.devices

import agency.android.client.pairing.*
import agency.android.settings.SettingsWords
import org.junit.Assert.*
import org.junit.Test

/** The words of the list and of the removal, in the owner's agreed Japanese (the answers to t945, lhja and xweg): the web's, with the one sentence of the picture about the prompts. */
class DeviceRemovalWordsTest {
    private val ja = SettingsWords.forLanguage("ja")
    private val en = SettingsWords.forLanguage("en")
    private val names = mapOf("acme" to "Acme", "studio" to "Studio")
    private val own = "KEY-own"

    private fun device(id: String, key: String, label: String, at: String? = null) = Device(id, key, label, at)
    private val list = DeviceList(listOf(
        OrgDevices("acme", listOf(device("d-own", own, "Pixel 9", "2026-12-02T09:30:00Z"), device("d-pc", "KEY-pc", "会社のパソコン", "2026-12-05T09:30:00Z"), device("d-ph", "KEY-ph", "予備のスマホ"))),
        OrgDevices("studio", listOf(device("s-own", own, "Pixel 9"), device("s-pc", "KEY-pc", "会社のパソコン"))),
    ), emptyList())
    private val pc = deviceRows(list, own).first { it.publicKey == "KEY-pc" }
    private val plan = removalPlanOf(list, "KEY-pc", own)

    @Test fun thisAppsRowIsFirstAndTheOthersKeepTheNodesOrderOneForEachKey() {
        val rows = deviceRows(list, own)
        assertEquals(listOf("KEY-own", "KEY-pc", "KEY-ph"), rows.map { it.publicKey })
        assertEquals(listOf(true, false, false), rows.map { it.isThisDevice })
        assertTrue(deviceRows(list, null).none { it.isThisDevice })
        val ownSecond = DeviceList(listOf(OrgDevices("acme", listOf(device("d-pc", "KEY-pc", "PC"), device("d-own", own, "Pixel 9")))), emptyList())
        assertEquals(listOf(own, "KEY-pc"), deviceRows(ownSecond, own).map { it.publicKey })
        assertEquals("2026-12-02T09:30:00Z", rows.first().addedAt)
    }

    @Test fun theConfirmationNamesTheDeviceByItsCodeAndSaysWhereItGoesAndWhatItCosts() {
        val sheet = removalSheet(RemovalConfirm(pc, plan, "7F3A-91C2-5E0D", QueuedCount(2, 1, 0, false)), names, ja)
        assertEquals("会社のパソコンの登録を解除しますか?", sheet.title)
        assertEquals("会社のパソコン(照合コード 7F3A-91C2-5E0D)は、二度と署名できなくなります。", sheet.body)
        assertEquals("Acme, Studio での登録が解除されます。", sheet.fromOrgs)
        assertNull(sheet.stillIn)
        assertEquals(listOf(
            "ノードが預かっていて、まだチームに渡っていない決定のうち、会社のパソコンで署名した決定が 2 件あります。会社のパソコンの登録を解除すると、ノードはこれらを拒否します。",
            "ノードが預かっていて、まだチームに渡っていない決定のうち 1 件は、署名したブラウザやアプリが記録されていません。会社のパソコンで署名した決定は、登録を解除すると拒否されます。",
        ), sheet.counts)
        assertEquals("この端末の認証（指紋か顔）が、組織ごとに 1 回あります。Acme と Studio で、2 回です。", sheet.authCount)
        assertEquals("会社のパソコンの登録を解除", sheet.confirm)
        assertEquals("キャンセル", sheet.cancel)
    }

    @Test fun aDeviceListedInOneOrgSaysNoOrgsAndOnePrompt() {
        val ph = deviceRows(list, own).first { it.publicKey == "KEY-ph" }
        val sheet = removalSheet(RemovalConfirm(ph, removalPlanOf(list, "KEY-ph", own), "AAAA-BBBB-CCCC", null), names, ja)
        assertNull(sheet.fromOrgs)
        assertTrue(sheet.counts.isEmpty())
        assertEquals("この端末の認証（指紋か顔）が、組織ごとに 1 回あります。Acme で、1 回です。", sheet.authCount)
    }

    @Test fun theDecisionsTheNodeHoldsAreSaidAsTheWebSaysThem() {
        assertTrue(queuedLines(QueuedCount(0, 0, 0, false), "PC", ja).isEmpty())
        assertEquals(listOf("ノードが預かっていて、まだチームに渡っていない決定が 3 件あります。PCで署名した決定は、登録を解除すると拒否されます。"), queuedLines(QueuedCount(0, 3, 0, false), "PC", ja))
        assertEquals(listOf("ノードが預かっていて、まだチームに渡っていない決定が 3 件以上あります。PCで署名した決定は、登録を解除すると拒否されます。"), queuedLines(QueuedCount(0, 3, 0, true), "PC", ja))
        assertEquals(1, queuedLines(QueuedCount(1, 0, 4, false), "PC", ja).size)
        assertTrue(queuedLines(QueuedCount(1, 0, 4, true), "PC", ja).single().contains("1 件以上"))
        assertTrue(queuedLines(QueuedCount(0, 0, 2, false), "PC", ja).isEmpty())
    }

    @Test fun anOrgThisAppCannotSignInIsSaidAsStillListedWithTheWordForThisDevice() {
        val partial = DeviceList(listOf(
            OrgDevices("acme", listOf(device("d-own", own, "Pixel 9"), device("d-pc", "KEY-pc", "PC"))), OrgDevices("studio", listOf(device("s-pc", "KEY-pc", "PC"), device("s-x", "KEY-x", "X")))), emptyList())
        val sheet = removalSheet(RemovalConfirm(deviceRows(partial, own).first { it.publicKey == "KEY-pc" }, removalPlanOf(partial, "KEY-pc", own), "A", null), names, ja)
        assertEquals("Studio にはまだ載っています。この端末はそこに登録されていないため、登録の解除に署名できません。", sheet.stillIn)
        assertEquals("この端末の認証（指紋か顔）が、組織ごとに 1 回あります。Acme で、1 回です。", sheet.authCount)
    }

    @Test fun threeOrMoreOrgsAreListedWithTheSeparatorAndTwoWithTheWordForBoth() {
        val three = mapOf("acme" to "Acme", "studio" to "Studio", "lab" to "Lab")
        assertEquals("Acme と Studio", orgsList(listOf("acme", "studio"), three, ja))
        assertEquals("Acme、Studio、Lab", orgsList(listOf("acme", "studio", "lab"), three, ja))
        assertEquals("Acme and Studio", orgsList(listOf("acme", "studio"), three, en))
        assertEquals("Acme, Studio, Lab", orgsList(listOf("acme", "studio", "lab"), three, en))
        assertEquals("Acme", orgsList(listOf("acme"), three, ja))
    }

    @Test fun theRowOfThisAppHasNoButtonAndAnotherHasOneUnlessItIsTheLastOfAnOrg() {
        assertEquals(RowAction.Said(null), rowActionOf(deviceRows(list, own).first { it.isThisDevice }, list, own, names, ja))
        assertTrue(rowActionOf(pc, list, own, names, ja) is RowAction.Remove)
        assertEquals(RowAction.Said(null), rowActionOf(pc, list, null, names, ja))
        val last = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own, "Pixel 9"), device("d-ph", "KEY-ph", "予備のスマホ"))), OrgDevices("studio", listOf(device("s-ph", "KEY-ph", "予備のスマホ")))), emptyList())
        val phone = deviceRows(last, own).first { it.publicKey == "KEY-ph" }
        assertEquals(
            RowAction.Said("予備のスマホは、Studioでのただ 1 つのブラウザかアプリです。登録を解除すると、そこでは誰も署名できなくなるため、ここでは解除できません。先に別のブラウザかアプリを登録してください。このノードを動かしているマシンで agency device-add を実行しても、登録できます。"),
            rowActionOf(phone, last, own, names, ja),
        )
    }

    @Test fun aDeviceListedOnlyWhereThisAppIsNotAddedHasNoButtonAndSaysWhereItStays() {
        val elsewhere = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own, "Pixel 9"))), OrgDevices("studio", listOf(device("s-pc", "KEY-pc", "PC"), device("s-x", "KEY-x", "X")))), emptyList())
        val row = deviceRows(elsewhere, own).first { it.publicKey == "KEY-pc" }
        assertEquals(
            RowAction.Said("Studio にはまだ載っています。この端末はそこに登録されていないため、登録の解除に署名できません。"),
            rowActionOf(row, elsewhere, own, names, ja),
        )
    }

    @Test fun aRemovalFromEveryOrgSaysSoAndOneThatLeftSomeOrgsSaysWhichAndWhichWait() {
        val after = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own, "Pixel 9"))), OrgDevices("studio", listOf(device("s-own", own, "Pixel 9")))), emptyList())
        val done = removalReport("会社のパソコン", "KEY-pc", plan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null), RemovalStep.Taken("studio", DeviceChangeOutcome.APPLIED, null)), after, names, ja)
        assertEquals(RemovalNotice("会社のパソコンの登録を解除しました。二度と署名できません。"), done.notice)
        assertTrue(done.notes.isEmpty())
        val stillInStudio = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own, "Pixel 9"))), OrgDevices("studio", listOf(device("s-own", own, "Pixel 9"), device("s-pc", "KEY-pc", "会社のパソコン")))), emptyList())
        val cancelled = removalReport("会社のパソコン", "KEY-pc", plan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null), RemovalStep.NotSigned("studio")), stillInStudio, names, ja)
        assertEquals(RemovalNotice("会社のパソコンのAcmeでの登録を解除しました。そこでは二度と署名できません。"), cancelled.notice)
        assertEquals(listOf("Studio の分は、署名を待っています。もう一度「登録を解除」を押すと、続けます。"), cancelled.notes)
    }

    @Test fun aCancelledFirstPromptSendsNothingAndSaysNothing() {
        val report = removalReport("会社のパソコン", "KEY-pc", plan, listOf(RemovalStep.NotSigned("acme")), list, names, ja)
        assertNull(report.notice)
        assertTrue(report.notes.isEmpty())
    }

    @Test fun aChangeHeldForTheRootsOwnerSaysSoAndIsNotSaidToBeDone() {
        val report = removalReport("会社のパソコン", "KEY-pc", plan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.PENDING, null), RemovalStep.Taken("studio", DeviceChangeOutcome.APPLIED, null)), list, names, ja)
        assertEquals(listOf("ここでは登録の解除をリクエストしました。組織の鍵のノードが署名すると有効になります。そのノードで agency root-sign を実行してください。"), report.notes)
        assertNull("the list still has the device, so nothing is said to be done", report.notice)
    }

    @Test fun aRefusalOrAFailureIsToldAsSuch() {
        val refused = removalReport("PC", "KEY-pc", plan, listOf(RemovalStep.Refused("acme", 409, "the root's node says no")), list, names, ja)
        assertEquals(RemovalNotice("ブラウザやアプリの登録を解除できませんでした。", isError = true), refused.notice)
        assertEquals(listOf("ブラウザやアプリの登録を解除できませんでした。 the root's node says no"), refused.notes)
    }

    @Test fun aChangeWhoseAnswerDidNotComeOrAfterWhichTheListCannotBeReadIsSaidAsNotKnownNeverAsRemoved() {
        val notKnown = RemovalNotice("ノードの答えが届かなかったため、登録を解除できたかどうか分かりません。一覧は、いまの状態を示しています。")
        assertEquals(notKnown, removalReport("PC", "KEY-pc", plan, listOf(RemovalStep.NotKnown("acme")), null, names, ja).notice)
        assertEquals("the list still has the device", notKnown, removalReport("PC", "KEY-pc", plan, listOf(RemovalStep.NotKnown("acme")), list, names, ja).notice)
        val taken = listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null), RemovalStep.Taken("studio", DeviceChangeOutcome.APPLIED, null))
        assertEquals("the answers came, the list did not", notKnown, removalReport("PC", "KEY-pc", plan, taken, null, names, ja).notice)
        assertEquals(
            RemovalNotice("The node’s answer did not come back, so it is not known whether the removal took effect. The list shows the devices as they are now."),
            removalReport("PC", "KEY-pc", plan, listOf(RemovalStep.NotKnown("acme")), null, names, en).notice,
        )
        val after = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own, "Pixel 9"))), OrgDevices("studio", listOf(device("s-own", own, "Pixel 9")))), emptyList())
        assertEquals("a list without the device says it is removed", RemovalNotice("PCの登録を解除しました。二度と署名できません。"),
            removalReport("PC", "KEY-pc", plan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null), RemovalStep.NotKnown("studio")), after, names, ja).notice)
        assertNull("nothing was sent", removalReport("PC", "KEY-pc", plan, listOf(RemovalStep.NotSigned("acme")), null, names, ja).notice)
        assertNull("only a refusal: the note says it", removalReport("PC", "KEY-pc", plan, listOf(RemovalStep.Refused("acme", 409, "no")), null, names, ja).notice)
    }

    @Test fun theWordsAreTheWebsInBothLanguagesAndEnglishSaysThisDevice() {
        assertEquals("この端末", ja.text("devices.thisDevice"))
        assertEquals("this device", en.text("devices.thisDevice"))
        assertEquals("ブラウザやアプリの登録を解除します", ja.text("devices.remove.authTitle"))
        assertEquals("Acme(1 / 2)", ja.text("devices.remove.authSubtitle", "org" to "Acme", "position" to 1, "total" to 2))
        assertEquals("会社のパソコン(照合コード 7F3A-91C2-5E0D)の登録を解除します。二度と署名できません。", ja.text("devices.remove.authDescription", "label" to "会社のパソコン", "code" to "7F3A-91C2-5E0D"))
        assertEquals("12/02に登録", ja.text("devices.addedOn", "when" to "12/02"))
        assertEquals("解除しています…", ja.text("devices.remove.removing"))
    }

    @Test fun theDayAWasAddedIsShortAndNoneForATimeThatCannotBeRead() {
        val zone = java.time.ZoneId.of("UTC")
        assertEquals("12/02", addedDay("2026-12-02T09:30:00Z", java.util.Locale.JAPAN, zone))
        assertEquals("Dec 2", addedDay("2026-12-02T09:30:00Z", java.util.Locale.US, zone))
        assertNull(addedDay("not a time", java.util.Locale.JAPAN, zone))
        assertNull(addedDay(null, java.util.Locale.JAPAN, zone))
    }

    @Test fun anAnswerLostForAChangeTheListShowsDoneIsNotSaidToBeUnknown() {
        val phPlan = removalPlanOf(list, "KEY-ph", own)
        val after = DeviceList(listOf(OrgDevices("acme", list.orgs.first().devices.filter { it.publicKey != "KEY-ph" }), list.orgs[1]), emptyList())
        val report = removalReport("予備のスマホ", "KEY-ph", phPlan, listOf(RemovalStep.NotKnown("acme")), after, names, ja)
        assertEquals("予備のスマホの登録を解除しました。二度と署名できません。", report.notice?.text)
        assertTrue(report.notes.isEmpty())
    }

    @Test fun aRemovalTheListShowsDoneAndNoStepLostSaysNothingOfAnswers() {
        val phPlan = removalPlanOf(list, "KEY-ph", own)
        val after = DeviceList(listOf(OrgDevices("acme", list.orgs.first().devices.filter { it.publicKey != "KEY-ph" }), list.orgs[1]), emptyList())
        val report = removalReport("予備のスマホ", "KEY-ph", phPlan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null)), after, names, ja)
        assertTrue(report.notes.isEmpty())
        assertNotNull(report.notice)
    }

    @Test fun anAnswerLostForAnOrgTheListShowsDoneIsNotSaidToBeUnknownWhileAnotherOrgStillListsTheDevice() {
        val after = DeviceList(listOf(OrgDevices("acme", list.orgs.first().devices.filter { it.publicKey != "KEY-pc" }), list.orgs[1]), emptyList())
        val steps = listOf(RemovalStep.NotKnown("acme"), RemovalStep.Taken("studio", DeviceChangeOutcome.PENDING, null))
        val report = removalReport("会社のパソコン", "KEY-pc", plan, steps, after, names, ja)
        assertNotEquals(ja.text("devices.remove.notKnown"), report.notice?.text)
        assertFalse(ja.text("devices.remove.notKnown") in report.notes)
    }

    @Test fun aChangeHandedOnToTheRootsNodeWhileTheListStillHasTheDeviceIsTold() {
        val phPlan = removalPlanOf(list, "KEY-ph", own)
        val delivered = removalReport("予備のスマホ", "KEY-ph", phPlan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.DELIVERED, null)), list, names, ja)
        assertNull(delivered.notice)
        assertEquals(listOf("組織の鍵のノードに渡しました。このノードが追いつくと、一覧に反映されます。"), delivered.notes)
        val inEnglish = removalReport("Spare phone", "KEY-ph", phPlan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.DELIVERED, null)), list, names, en)
        assertEquals(listOf("Handed to the root key’s node. The list shows it once this node has caught up."), inEnglish.notes)
    }

    @Test fun aChangeHandedOnForAnOrgTheListShowsDoneSaysNothingOfBeingHandedOn() {
        val phPlan = removalPlanOf(list, "KEY-ph", own)
        val after = DeviceList(listOf(OrgDevices("acme", list.orgs.first().devices.filter { it.publicKey != "KEY-ph" }), list.orgs[1]), emptyList())
        val report = removalReport("予備のスマホ", "KEY-ph", phPlan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.DELIVERED, null)), after, names, ja)
        assertTrue(report.notes.isEmpty())
        assertNotNull(report.notice)
    }

    @Test fun aChangeHandedOnWithAListThatCannotBeReadIsSaidAsNotKnownAndNotAsHandedOn() {
        val phPlan = removalPlanOf(list, "KEY-ph", own)
        val report = removalReport("予備のスマホ", "KEY-ph", phPlan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.DELIVERED, null)), null, names, ja)
        assertTrue(report.notes.isEmpty())
        assertEquals(ja.text("devices.remove.notKnown"), report.notice?.text)
    }

    @Test fun aHandedOnChangeForAnOrgTheListShowsDoneIsNotToldWhileAnotherOrgStillListsTheDevice() {
        val after = DeviceList(listOf(list.orgs.first(), OrgDevices("studio", list.orgs[1].devices.filter { it.publicKey != "KEY-pc" })), emptyList())
        val steps = listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null), RemovalStep.Taken("studio", DeviceChangeOutcome.DELIVERED, null))
        val report = removalReport("会社のパソコン", "KEY-pc", plan, steps, after, names, ja)
        assertFalse(ja.text("devices.remove.handedOn") in report.notes)
    }

    @Test fun anAnswerLostAtTheSecondOrgIsToldEvenWhenTheFirstOrgIsDone() {
        val after = DeviceList(list.orgs.map { org -> if (org.org == "acme") org.copy(devices = org.devices.filter { it.publicKey != "KEY-pc" }) else org }, emptyList())
        val report = removalReport("会社のパソコン", "KEY-pc", plan, listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null), RemovalStep.NotKnown("studio")), after, names, ja)
        val notKnown = ja.text("devices.remove.notKnown")
        assertEquals(ja.text("devices.remove.removedFrom", "label" to "会社のパソコン", "orgs" to "Acme"), report.notice?.text)
        assertEquals(listOf(notKnown), report.notes)
    }

    @Test fun anAnswerLostForAnOrgTheListStillShowsWhenNothingElseIsSaidIsToldOnceByTheNotice() {
        val phPlan = removalPlanOf(list, "KEY-ph", own)
        val report = removalReport("予備のスマホ", "KEY-ph", phPlan, listOf(RemovalStep.NotKnown("acme")), list, names, ja)
        assertEquals(ja.text("devices.remove.notKnown"), report.notice?.text)
        assertTrue(report.notes.isEmpty())
    }

    @Test fun aCancelWithAListThatCannotBeReadSaysNothingOfAnswers() {
        val report = removalReport("会社のパソコン", "KEY-pc", plan, listOf(RemovalStep.NotSigned("acme")), null, names, ja)
        assertFalse(ja.text("devices.remove.notKnown") in report.notes)
        assertNull(report.notice)
    }
}
