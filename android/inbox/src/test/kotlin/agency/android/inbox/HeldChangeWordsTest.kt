package agency.android.inbox

import agency.android.client.held.HeldFields
import agency.android.client.held.HeldNames
import agency.android.client.held.HeldNewKpi
import agency.android.client.held.HeldTarget
import agency.android.client.held.APPROVABLE_KINDS
import agency.android.client.held.approvalSentence
import agency.android.client.held.canApprove
import agency.android.client.held.describeHeldChange
import agency.android.client.inbox.RootChange
import kotlinx.serialization.json.Json
import org.junit.Assert.*
import org.junit.Test

/**
 * The kinds of held change beyond the four that name a member or a device (the owner's answer to agency#3829): worded from the kind and the fields in Japanese, by the names the org gives, and
 * the node's own words where the wire or the org cannot say it. English keeps the node's own English for them.
 */
class HeldChangeWordsTest {
    private val ja = InboxWords.forLanguage("ja").held
    private val en = InboxWords.forLanguage("en").held
    private fun change(kind: String, vararg set: Pair<String, Any?>): HeldFields {
        val given = set.toMap()
        return HeldFields(kind, "acme", "the node's english", given["member"] as String?, given["label"] as String?, given["device"] as String?,
            given["team"] as String?, given["epic"] as String?, given["kpi"] as String?, given["replaces"] as String?, given["unit"] as String?,
            given["value"] as String?, given["by"] as String?, given["weeklyBudgetUsd"] as Long?, given["custody"] as List<String>?, given["changes"] as List<String>?,
            given["keyCustody"] as String?, given["key"] as String?, given["keyCode"] as String?)
    }
    private val names = HeldNames(
        units = mapOf("acme/web" to "Web"), teams = mapOf("acme/app" to "アプリ"), kpis = mapOf("acme/signups" to "Sign-ups", "acme/revenue" to "Revenue"),
        targets = mapOf("acme/web/signups" to HeldTarget("300", "2026-12-01")), budgets = mapOf("acme/web" to 300L),
    )
    private fun said(change: HeldFields, names: HeldNames? = HeldNames.NONE) = describeHeldChange(change, names, ja)

    @Test fun aNewKpiIsNamedWithItsUnitAndWhichWayIsBetterNeverInTheNodesEnglish() {
        fun added(kpi: HeldNewKpi?) = said(change("addKpi").copy(newKpi = kpi))
        val count = HeldNewKpi("登録者数", "count", goodWhen = "higher")
        assertEquals("組織の KPI「登録者数」を足す（単位: 件、高いほどよい）", added(count))
        assertEquals("組織の KPI「登録者数」を足す（単位: %、低いほどよい）", added(count.copy(unit = "percent", goodWhen = "lower")))
        assertEquals("組織の KPI「登録者数」を足す（単位: 倍、高いほどよい）", added(count.copy(unit = "ratio")))
        assertEquals("組織の KPI「登録者数」を足す（単位: 秒、高いほどよい）", added(count.copy(unit = "seconds")))
        assertEquals("組織の KPI「登録者数」を足す（単位: ドル、高いほどよい）", added(count.copy(unit = "money", currency = "USD")))
        assertEquals("組織の KPI「登録者数」を足す（単位: JPY、高いほどよい）", added(count.copy(unit = "money", currency = "JPY")))
        val unread = listOf(null, count.copy(unit = null), count.copy(unit = "usd"), count.copy(unit = "money"), count.copy(goodWhen = null), count.copy(goodWhen = "sideways"))
        for (kpi in unread) assertEquals("$kpi", "the node's english", added(kpi))
    }

    @Test fun theNodesAnswerIsReadIntoTheNewKpi() {
        fun read(newKpi: String) = Json.decodeFromString<RootChange>(
            """{"id":"h","org":"acme","kind":"addKpi","what":"the node's english","receivedAt":"2026-12-23T00:00:00Z","newKpi":$newKpi}""").fields.newKpi
        assertEquals(HeldNewKpi("登録者数", "count", goodWhen = "higher"), read("""{"id":"kpi-1","label":"登録者数","kind":"product","unit":"count","goodWhen":"higher"}"""))
        assertEquals(HeldNewKpi("Revenue", "money", "USD"), read("""{"label":"Revenue","unit":"money","currency":"USD","goodWhen":7}"""))
        for (other in listOf("null", "\"signups\"", "{}", """{"label":""}""")) assertNull(other, read(other))
    }

    @Test fun theFourSentencesAreAsTheyWere() {
        assertEquals("組織のメンバー Carol（carol）の追加", said(change("addMember", "member" to "carol", "label" to "Carol")))
        assertEquals("bob のブラウザやアプリ「iPhone」の登録", said(change("addDevice", "member" to "bob", "label" to "iPhone")))
        assertEquals("bob のブラウザやアプリ d1 の登録解除", said(change("removeDevice", "member" to "bob", "device" to "d1")))
        assertEquals("bob のブラウザやアプリ d1 の名前を「Work」に変える", said(change("renameDevice", "member" to "bob", "device" to "d1", "label" to "Work")))
    }

    @Test fun aSeatThatBecomesAMember() {
        assertEquals("まだ参加していない人 s1 を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）", said(change("claimSeat", "member" to "s1", "label" to "iPhone")))
    }

    @Test fun anAimByTheNamesMovedAndTakenOff() {
        val set = change("setAim", "team" to "app", "epic" to "P-12", "kpi" to "signups")
        assertEquals("チーム「アプリ」の方針で、プロジェクト「P-12」の狙いを KPI「Sign-ups」にする", said(set, names))
        assertEquals("チーム「アプリ」の方針で、プロジェクト「P-12」の狙いを KPI「Revenue」から KPI「Sign-ups」に変える", said(set.copy(replaces = "revenue"), names))
        assertEquals("チーム「アプリ」の方針から、プロジェクト「P-12」の KPI「Sign-ups」への狙いを外す", said(change("clearAim", "team" to "app", "epic" to "P-12", "kpi" to "signups"), names))
    }

    @Test fun theIdStandsWhereTheOrgGivesNoName() {
        assertEquals("チーム「app」の方針で、プロジェクト「P-12」の狙いを KPI「signups」にする", said(change("setAim", "team" to "app", "epic" to "P-12", "kpi" to "signups")))
        assertEquals("チーム「other」から、KPI「x」の目標を外す", said(change("clearTarget", "unit" to "other", "kpi" to "x"), names))
        assertNull("the same id is another unit in another org", HeldNames(units = mapOf("lab/web" to "Lab Web")).unit("acme", "web"))
    }

    @Test fun aTeamThatIsAUnitIsNamedByItsUnitWhenTheListDoesNotNameIt() {
        val aim = change("setAim", "team" to "web", "epic" to "P", "kpi" to "signups")
        assertEquals("チーム「Web」の方針で、プロジェクト「P」の狙いを KPI「Sign-ups」にする", said(aim, HeldNames(units = mapOf("acme/web" to "Web"), kpis = mapOf("acme/signups" to "Sign-ups"))))
        assertEquals("チーム「ウェブ」の方針で、プロジェクト「P」の狙いを KPI「signups」にする", said(aim, HeldNames(units = mapOf("acme/web" to "Web"), teams = mapOf("acme/web" to "ウェブ"))))
    }

    @Test fun aTargetWithThePresentOneOnlyWhenTheOrgHoldsIt() {
        val set = change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "500", "by" to "2026-12-31")
        assertEquals("チーム「web」の KPI「signups」の目標を、2026-12-31 までに 500 にする", said(set))
        assertEquals("チーム「Web」の KPI「Sign-ups」の目標を、2026-12-01 までに 300 から、2026-12-31 までに 500 に変える", said(set, names))
        assertEquals("チーム「Web」の KPI「Revenue」の目標を、2026-12-31 までに 500 にする", said(set.copy(kpi = "revenue"), names))
        assertEquals("チーム「Web」から、KPI「Sign-ups」の目標を外す", said(change("clearTarget", "unit" to "web", "kpi" to "signups"), names))
    }

    @Test fun aBudgetWithThePresentOneOnlyWhenTheOrgHoldsItAndOneTakenAwayOnlyWithItsAmount() {
        val set = change("setUnitBudget", "unit" to "web", "weeklyBudgetUsd" to 500L)
        assertEquals("チーム「web」の週次予算を 500 米ドルにする", said(set))
        assertEquals("チーム「Web」の週次予算を、300 米ドルから 500 米ドルに変える", said(set, names))
        assertEquals("チーム「web」の週次予算を 0 米ドルにする", said(set.copy(weeklyBudgetUsd = 0)))
        val clear = change("clearUnitBudget", "unit" to "web")
        assertEquals("チーム「Web」の週次予算（300 米ドル）を取り除く", said(clear, names))
        assertEquals("the node's english", said(clear))
        assertEquals("the node's english", said(clear.copy(unit = "other"), names))
    }

    @Test fun whoMayWriteToATeamsAgents() {
        assertEquals("チーム「アプリ」のエージェントに、鍵をハードウェアに置くアプリに加えて、ブラウザからも書けるようにする", said(change("setTalkCustody", "team" to "app", "custody" to listOf("hardware", "browser")), names))
        assertEquals("チーム「アプリ」のエージェントに書けるのを、鍵をハードウェアに置くブラウザやアプリだけにする", said(change("setTalkCustody", "team" to "app", "custody" to listOf("hardware")), names))
        assertEquals("the node's english", said(change("setTalkCustody", "team" to "app", "custody" to listOf("file")), names))
        assertEquals("the node's english", said(change("setTalkCustody", "team" to "app"), names))
    }

    @Test fun anAgentsChangeIsAJapaneseFrameWithTheNodesEnglishLinesAfterItUnchanged() {
        assertEquals("エージェント bot-1 がチーム「Web」で変えた内容への署名: add member erin (Erin); remove device d2 of bob",
            said(change("unitChange", "member" to "bot-1", "unit" to "web", "changes" to listOf("add member erin (Erin)", "remove device d2 of bob")), names))
    }

    @Test fun whatSomebodyWroteIsMadePrintableAndQuoted() {
        assertTrue(said(change("setAim", "team" to "app", "epic" to "P\u202E-12", "kpi" to "signups"), names).contains("プロジェクト「P?-12」"))
    }

    @Test fun theNodesOwnWordsStandForAnUnknownKindAndForAKnownKindThatLacksAFieldItsSentenceNeeds() {
        assertEquals("the node's english", said(change("rotateMoon"), names))
        val odd = listOf(
            change("claimSeat", "member" to "s1"), change("setAim", "team" to "app", "kpi" to "k"), change("clearAim", "epic" to "P", "kpi" to "k"),
            change("setTarget", "unit" to "web", "kpi" to "k", "value" to "1"), change("clearTarget", "unit" to "web"), change("setUnitBudget", "unit" to "web"),
            change("unitChange", "member" to "b", "unit" to "web"),
        )
        for (one in odd) assertEquals(one.kind, "the node's english", said(one, names))
        assertEquals("", describeHeldChange(HeldFields(null, "acme", null), names, ja))
    }

    @Test fun whileTheNamesAreReadTheNodesWordsStandAndNoIdStandsForAName() {
        assertEquals("the node's english", said(change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "5", "by" to "2026-12-31"), null))
        assertEquals("組織のメンバー Carol（carol）の追加", said(change("addMember", "member" to "carol", "label" to "Carol"), null))
    }

    @Test fun englishKeepsTheNodesOwnEnglishForTheKindsBeyondTheFour() {
        assertEquals("Add member Carol (carol)", describeHeldChange(change("addMember", "member" to "carol", "label" to "Carol"), names, en))
        assertEquals("the node's english", describeHeldChange(change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "5", "by" to "2026-12-31"), names, en))
    }

    @Test fun anApprovalShowsTheChangesOwnSentenceAndNeverTheNodesWords() {
        val set = change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "500", "by" to "2026-12-31")
        assertEquals(describeHeldChange(set, names, ja), approvalSentence(set, names, ja))
        assertNotEquals("the node's english", approvalSentence(set, names, ja))
        val carol = change("addMember", "member" to "carol", "label" to "Carol", "key" to "KEY", "keyCode" to "7F3A-91C2-5E0D")
        assertEquals("組織のメンバー Carol（carol）の追加\n照合コード: 7F3A-91C2-5E0D", approvalSentence(carol, HeldNames.NONE, ja))
        assertEquals("Add member Carol (carol)\nPairing code: 7F3A-91C2-5E0D", approvalSentence(carol, HeldNames.NONE, en))
    }

    @Test fun aChangeThatTheAppCannotSayFromItsFieldsHasNoApprovalSentence() {
        assertNull("English keeps the node's own words for this kind", approvalSentence(change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "5", "by" to "2026-12-31"), names, en))
        assertNull("a kind the app does not know", approvalSentence(change("rotateMoon"), names, ja))
        assertNull("a field its sentence needs is missing", approvalSentence(change("addMember", "member" to "carol"), names, ja))
        assertNull("the names are still being read", approvalSentence(change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "5", "by" to "2026-12-31"), null, ja))
        assertNull("no kind", approvalSentence(HeldFields(null, "acme", "words"), names, ja))
    }

    @Test fun aKeyThatTheApprovalBindsIsSaidWithItsPairingCodeAndWhereItIsKeptEachOnALineOfItsOwn() {
        val device = change("addDevice", "member" to "bob", "label" to "Phone", "key" to "KEY", "keyCode" to "7F3A-91C2-5E0D", "keyCustody" to "hardware")
        val said = "bob のブラウザやアプリ「Phone」の登録\n照合コード: 7F3A-91C2-5E0D"
        assertEquals("$said\n鍵の保管場所: ハードウェア", approvalSentence(device, HeldNames.NONE, ja))
        assertEquals("Add device Phone for bob\nPairing code: 7F3A-91C2-5E0D\nWhere its key is kept: hardware", approvalSentence(device, HeldNames.NONE, en))
        assertEquals("$said\n鍵の保管場所: ブラウザのプロファイル", approvalSentence(device.copy(keyCustody = "browser"), HeldNames.NONE, ja))
        assertEquals("$said\n鍵の保管場所: ファイル", approvalSentence(device.copy(keyCustody = "file"), HeldNames.NONE, ja))
        assertEquals("a device that says nothing has no custody line", said, approvalSentence(device.copy(keyCustody = null), HeldNames.NONE, ja))
        assertNull("a custody the app has no name for is not approved", approvalSentence(device.copy(keyCustody = "vault"), HeldNames.NONE, ja))
        assertEquals("the owner's list of changes carries neither line", "bob のブラウザやアプリ「Phone」の登録", describeHeldChange(device, HeldNames.NONE, ja))
    }

    @Test fun aChangeThatPutsAKeyInTheOrgIsNotApprovedWithoutACodeForThatKey() {
        val device = change("addDevice", "member" to "bob", "label" to "Phone", "key" to "KEY", "keyCode" to "7F3A-91C2-5E0D")
        assertNull("no code could be made", approvalSentence(device.copy(keyCode = null), HeldNames.NONE, ja))
        assertNull("an empty code", approvalSentence(device.copy(keyCode = " "), HeldNames.NONE, ja))
        assertNull("no key at all", approvalSentence(device.copy(key = null, keyCode = null), HeldNames.NONE, ja))
        assertNull("claiming a seat is a key too", approvalSentence(change("claimSeat", "member" to "seat-1", "label" to "Phone"), HeldNames.NONE, ja))
        val claim = change("claimSeat", "member" to "seat-1", "label" to "Phone", "key" to "KEY", "keyCode" to "7F3A-91C2-5E0D")
        assertEquals("まだ参加していない人 seat-1 を、組織のメンバーにする（ブラウザやアプリ「Phone」で参加）\n照合コード: 7F3A-91C2-5E0D", approvalSentence(claim, HeldNames.NONE, ja))
        assertEquals("a change with no key says no code", "bob のブラウザやアプリ dev-1 の登録解除", approvalSentence(change("removeDevice", "member" to "bob", "device" to "dev-1"), HeldNames.NONE, ja))
    }

    @Test fun theButtonIsOfferedByTheKindAndTheSentenceAloneAndTheKeyIsRequiredWhereItIsShown() {
        val inList = HeldNames.NONE
        for (kind in listOf("addMember", "addDevice", "claimSeat")) {
            val listed = change(kind, "member" to "bob", "label" to "Phone")
            assertTrue("$kind is offered from the list's fields, which carry no key", canApprove(listed, inList, ja))
            assertNull("$kind is confirmed only from the terms, which give the key", approvalSentence(listed, inList, ja))
        }
        assertFalse("an agent's version", canApprove(change("unitChange", "member" to "bob", "unit" to "web", "changes" to listOf("one")), names, ja))
        assertFalse("a field its sentence needs is missing", canApprove(change("addDevice", "member" to "bob"), inList, ja))
        assertFalse("a kind the app does not know", canApprove(change("rotateMoon"), inList, ja))
        assertFalse("English keeps the node's own words for this kind", canApprove(change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "5", "by" to "2026-12-31"), names, en))
        assertFalse("the names are still being read", canApprove(change("setTarget", "unit" to "web", "kpi" to "signups", "value" to "5", "by" to "2026-12-31"), null, ja))
    }

    @Test fun aVersionAnAgentSignedIsWordedButNeverApproved() {
        val agent = change("unitChange", "member" to "bob", "unit" to "web", "changes" to listOf("one"))
        assertNotEquals("the node's english", describeHeldChange(agent, names, ja))
        assertNull(approvalSentence(agent, names, ja))
    }

    @Test fun theApprovableKindsAreTheNodesTableMinusTheAgentsVersion() {
        assertEquals(
            setOf("addMember", "addDevice", "removeDevice", "renameDevice", "claimSeat", "setAim", "clearAim", "setTarget", "clearTarget", "setUnitBudget", "clearUnitBudget", "setTalkCustody"),
            APPROVABLE_KINDS,
        )
    }
}
