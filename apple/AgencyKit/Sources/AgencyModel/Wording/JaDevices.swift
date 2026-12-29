import AgencyAPI
import AgencyProtocol
import Foundation

extension Ja {
    /// The words of the devices screen, the web client's where it has them.
    public enum Devices {
        public static let title = "署名に使うブラウザとアプリ"
        public static let intro = "決定に署名するブラウザ、アプリ、コマンドラインは、それぞれ自分の鍵を持ちます。鍵はブラウザやアプリの中に残り、外へ取り出せません。決定にはこの鍵で署名します。"
        /// Said where this device's key takes the passcode: whoever knows the passcode can sign on the device, so a lost one is removed at once.
        public static let ifLost = "この iPhone や iPad のパスコードを知っている人は、このアプリで決定にも、ブラウザやアプリの登録と登録解除にも署名できます。なくしたときは、すぐに登録を解除して、そのあとに登録されたブラウザやアプリがないか、一覧で確かめてください。"
        public static let thisDevice = "このアプリ"
        /// The heading of the card that says whether APNs takes this phone's notices.
        public static let pushTitle = "プッシュ通知"
        public static let codeLabel = "このアプリの照合コード"
        public static let loadingList = "ノードに、署名に使うブラウザとアプリの一覧を問い合わせています…"
        public static let added = "このアプリは登録済みです。決定には、このアプリの鍵で署名します。"
        public static let yourDevices = "あなたのブラウザとアプリ"
        public static let copyID = "ID をコピー"
        public static let thisOne = "このアプリ"
        /// The row of the key this app had before it was moved to a new one, while the node still lists it.
        public static let earlierKey = "このアプリの前の鍵"
        public static let earlierKeyExplain = "鍵を移す前にこのアプリが使っていた鍵です。もう使いません。この行で登録を解除してください。"
        public static let requests = "登録を待っているブラウザやアプリ"
        public static let noRequests = "登録を待っているブラウザやアプリはありません。"
        public static func compareCode(_ label: String) -> String { "\(label)に表示されたコードが、次のコードと同じか確かめます。" }
        public static let compare = "1文字でも違うときや、心当たりがないときは、承認しないでください。知らない人が、あなたとして署名できるようになります。"
        public static let confirm = "コードが一致したので承認する"
        public static let confirming = "登録しています…"
        public static let nowhereToAdd = "新しいブラウザやアプリを登録できる組織に、このアプリは登録されていません。"
        public static let accountUnknown = "アカウントを読めませんでした。"
        public static let codeMismatch = "ノードが示したコードが、このアプリの鍵から計算したコードと違います。登録しないでください。"
        public static let malformedRequest = "このリクエストの鍵が正しくありません。登録しないでください。"
        /// Where a key is kept, as a person says it.
        public static func custodyName(_ custody: Custody) -> String {
            switch custody {
            case .hardware: "ハードウェア"
            case .browser: "ブラウザ"
            case .file: "ファイル"
            case .unknown: "不明"
            }
        }

        /// What a device that asked to be added says of where its key is kept, told as its word and never as a fact: nothing here can check it,
        /// and the pairing code is the check that ties the request to the device in the person's hand.
        public static func custodyClaim(_ custody: Custody?) -> String {
            switch custody {
            case nil: "登録を求めているブラウザやアプリは、鍵の保管場所を知らせていません。ファイルの鍵として扱います。"
            case .unknown?: "登録を求めているブラウザやアプリは、このアプリが知らない鍵の保管場所を知らせました。このアプリでは承認できません。"
            case .some(let known): "登録を求めているブラウザやアプリは、鍵を「\(custodyName(known))」に保管していると言っています。Agency にはこれを確かめられません。"
            }
        }

        /// How the request reached the node, as the node said it; a claim beside the pairing code, never a fact about the device.
        public static func via(_ via: RequestVia?) -> String {
            guard let via else { return "このリクエストがどう届いたかは、記録されていません。" }
            return switch via.kind {
            case .access:
                via.email.map { "このリクエストは、Access のサインイン（\($0)）で届きました。" } ?? "このリクエストは、Access のサインインで届きました。"
            case .oidc:
                via.subject.map { "このリクエストは、OIDC のサインイン（\($0)）で届きました。" } ?? "このリクエストは、OIDC のサインインで届きました。"
            case .local: "このリクエストは、ノードのあるマシンから、サインインなしで直接届きました。"
            case .unknown: "このリクエストがどう届いたかは、このアプリが知らない形です。"
            }
        }

        public static let planChanged = "承認できる組織が、画面に出したあとで変わりました。何も署名していません。表示を読み直したので、確かめてから、もう一度承認してください。"
        public static let unknownCustody = "登録を求めたブラウザやアプリが知らせた鍵の保管場所を、このアプリは知りません。アプリを更新してから、もう一度承認してください。"

        /// What the home node answers when it refuses the approval of an account's first device in an org (`POST /api/devices/first`).
        public enum FirstDevice {
            public static func refused(status: Int, org: String) -> String {
                switch status {
                case 403: "\(org) の最初のブラウザやアプリは、このアプリからは登録できません。同じノードの別の組織に、Face ID などで守られた鍵で登録されているアプリが必要です。"
                case 404: "\(org) は、このアカウントの組織ではありません。"
                case 409: "\(org) には、すでにこのアカウントのブラウザかアプリが登録されています。そのどれかで承認してください。"
                default: "\(org) への登録が、ノードに受け取られませんでした。登録を求め直してから、もう一度承認してください。"
                }
            }
        }

        /// What approving a request does, said before the tap, in the web's words (`devicesPage.plan` in `ja/devices.ts`, agency#2733).
        public enum Plan {
            public static func adds(_ orgs: [String]) -> String { "承認すると、\(list(orgs)) に登録されます。" }
            public static func waits(_ orgs: [String]) -> String {
                "\(list(orgs)) では、まだ登録されません。\(list(orgs)) に登録済みのブラウザかアプリで、そこでも承認してください。"
            }
            /// The orgs where the account has no device yet, which this app adds the key to through the home node.
            public static func firsts(_ orgs: [String]) -> String {
                "\(list(orgs)) には、まだブラウザもアプリも登録されていません。承認すると、このアプリの鍵で、最初のブラウザやアプリとして登録されます。"
            }
            /// This app is in none of the orgs that lack the key, so it adds nothing.
            public static func nothingHere(_ orgs: [String]) -> String {
                "このアプリは \(list(orgs)) に登録されていないので、ここでは承認できません。\(list(orgs)) に登録済みのブラウザかアプリで承認してください。"
            }
            static func list(_ orgs: [String]) -> String { orgs.joined(separator: "、") }
        }

        /// This app's own key in some of the account's orgs and not in the others (agency#2733), in the web's words (`devicesPage.lacking`).
        public enum Lacking {
            public static func title(_ orgs: [String]) -> String { "\(Plan.list(orgs))には、まだ登録されていません" }
            public static func lead(_ orgs: [String]) -> String {
                "\(Plan.list(orgs))で決定したりメッセージを送ったりするには、\(Plan.list(orgs))でも登録が必要です。"
            }
            public static func waiting(_ orgs: [String]) -> String {
                "\(Plan.list(orgs)) への登録を待っています。承認されると、この画面は自動で切り替わります。"
            }
            public static func ask(_ orgs: [String]) -> String { "\(Plan.list(orgs))への登録をリクエスト" }
            public static let asking = "登録を求めています…"
        }

        public static func addedAs(_ id: String) -> String { "このアプリの ID は \(id) です。" }
        public static func addedOn(_ when: String) -> String { "\(when)に登録" }
        public static func requestedAt(_ when: String) -> String { "\(when)にリクエスト" }
        public static func codeOf(_ label: String) -> String { "\(label) の照合コード" }
        public static func inOrgs(_ orgs: String) -> String { "組織: \(orgs)" }
        public static func confirmed(_ label: String) -> String { "\(label) を登録しました。" }
        public static func confirmFailed(_ reason: String) -> String { "登録できませんでした: \(reason)" }
        public static func listFailed(_ reason: String) -> String { "署名に使うブラウザとアプリの一覧を読めませんでした: \(reason)" }
        public static func faceIDReason(_ label: String) -> String { "ブラウザやアプリを登録する: \(label)" }
        /// Removing one of the person's devices, in the web's words (`devices.remove` in `ja/devices.ts`, agency#442) with this phone's own sentence for the
        /// device in use: its key cannot be added again, and the way back is a new key made in the settings.
        public enum Remove {
            public static let button = "登録を解除"
            public static func buttonFor(_ label: String) -> String { "\(label)の登録を解除" }
            public static func title(_ label: String) -> String { "\(label)の登録を解除しますか？" }
            public static func body(_ label: String, code: String?) -> String {
                code.map { "\(label)(照合コード \($0))は、二度と署名できなくなります。" } ?? "\(label)は、二度と署名できなくなります。"
            }
            public static func fromOrgs(_ orgs: String) -> String { "\(orgs) での登録が解除されます。" }
            public static let thisDevice = "いま使っているアプリです。登録を解除すると、このアプリはこの鍵では署名できなくなり、この鍵をもう一度登録することもできません。そのあとアプリは新しい鍵を作り、それは新しいアプリとして登録する必要があります。"
            /// Said after this device's own removal took effect and it made a new key: the removed key cannot sign, and the new one is not added yet.
            public static let thisDeviceRemoved = "このアプリの登録を解除しました。このアプリは新しい鍵を作りました。まだ登録されていません。このアプリからまた決めるには、この画面で登録をリクエストしてください。"
            /// Said instead of the confirmation when the decisions kept on this phone cannot be read now, so that nothing is known of which device
            /// signed them: there is nothing to send or discard, and the cause is said.
            public static let keptDecisionsUnreadable = "このアプリに残した決定を、いま読めないため、登録を解除できません。画面のロックを解除し、アプリを開き直してから、登録の解除をやり直してください。"
            /// Said instead of the confirmation when decisions signed with the key of the device to remove still wait to be sent.
            public static let keptDecisions = "まだ届いていない決定が残っています。登録を解除するブラウザやアプリの鍵で署名したものは、登録を解除するとすべて無効になります。送るか破棄してから登録を解除してください。"
            /// Said when the list the node gave just before the removal is not the one the person confirmed.
            public static let listChanged = "署名に使うブラウザとアプリの一覧が、確認したときと変わっていました。一覧を読み直したので、もう一度確認してください。"
            public static func keyNotMade(_ reason: String) -> String { "ブラウザやアプリの登録は解除しましたが、このアプリは新しい鍵を作れませんでした: \(reason)" }
            public static let confirm = "登録を解除"
            public static let cancel = "キャンセル"
            public static let removing = "解除しています…"
            public static func removed(_ label: String) -> String { "\(label)の登録を解除しました。二度と署名できません。" }
            public static func stillIn(_ orgs: String) -> String { "\(orgs) にはまだ載っています。このアプリはそこに登録されていないため、登録の解除に署名できません。" }
            public static func last(_ label: String, orgs: String) -> String {
                "\(label)は、\(orgs)でのただ 1 つのブラウザかアプリです。登録を解除すると、そこでは誰も署名できなくなるため、ここでは解除できません。先に別のブラウザかアプリを登録してください。このノードを動かしているマシンで agency device-add を実行しても、登録できます。"
            }
            /// What was being done; what happened follows it with no colon of its own (`failed(because:)`).
            public static let failed = "ブラウザやアプリの登録を解除できませんでした。"
            public static func failed(because tail: String) -> String { failed + tail }
            /// The removal is one the app does not make (it checks first, so this is for a list that changed meanwhile).
            public static let cannotHere = "このアプリの登録は、ここでは解除できません。一覧を読み直してください。"
            /// Said when the root's node holds the removal for its owner to sign: the same sentence as for an approval, with its own verb.
            public static func pendingRoot(command: String) -> String {
                "ここでは登録の解除をリクエストしました。組織の鍵のノードが署名すると有効になります。そのノードで \(command) を実行してください。"
            }
            /// What the system's sheet says: one confirmation signs the removal in every org that lists the device, so it says how many when there are several.
            public static func faceIDReason(_ label: String, orgs: Int) -> String {
                orgs > 1 ? "ブラウザやアプリの登録を解除: \(label)（\(orgs) つの組織で、まとめて署名します）" : "ブラウザやアプリの登録を解除: \(label)"
            }
        }

        /// Renaming one of the person's devices, in the web's words (`devicesPage.rename` in `ja/devicesPage.ts`), with this app's own word for the device: "アプリ".
        public enum Rename {
            public static let button = "名前を変える"
            public static func buttonFor(_ label: String) -> String { "\(label)の名前を変える" }
            public static func formFor(_ label: String) -> String { "\(label)の名前" }
            public static let field = "名前"
            public static let save = "保存"
            public static let saving = "保存しています…"
            public static let cancel = "キャンセル"
            public static let empty = "名前を入力してください。"
            public static let long = "80 文字以内にしてください。"
            public static func renamed(_ label: String) -> String { "名前を\(label)に変えました。" }
            public static func renamedIn(_ label: String, orgs: String) -> String { "\(orgs)で、名前を\(label)に変えました。" }
            public static func notAddedIn(_ orgs: String) -> String { "このアプリは\(orgs)に登録されていないため、そこでは新しい名前に署名できません。" }
            public static func stillOld(_ orgs: String) -> String { "\(orgs)では、まだ元の名前のままです。" }
            public static func failedIn(_ org: String, reason: String) -> String { "\(org)では名前を変えられませんでした: \(reason)" }
            /// The orgs give the device different names: each name with the orgs that give it.
            public static func apart(_ parts: [(label: String, orgs: String)]) -> String {
                "組織によって名前が違います: " + parts.map { "\($0.orgs)では\($0.label)" }.joined(separator: "、") + "。"
            }
            public static let gone = "このブラウザやアプリは、もう載っていません。"
            public static func failed(_ reason: String) -> String { "名前を変えられませんでした: \(reason)" }
            /// Said when the root's node holds the rename for its owner to sign.
            public static func pendingRoot(command: String) -> String {
                "新しい名前を送りました。組織の鍵のノードが署名すると有効になります。そのノードで \(command) を実行してください。"
            }
            /// What the system's sheet says: one confirmation signs the rename in every org that lists the device, so it says how many when there are several.
            public static func faceIDReason(_ label: String, orgs: Int) -> String {
                orgs > 1 ? "ブラウザやアプリの名前を変える: \(label)（\(orgs) つの組織で、まとめて署名します）" : "ブラウザやアプリの名前を変える: \(label)"
            }
        }

        /// An outcome the app does not know, with no message of the node's: never a success, so it says what is known and where the result is.
        public static let unknownOutcome = "ノードが、このアプリの知らない答えを返しました。結果は署名に使うブラウザとアプリの一覧で確かめてください。"

        /// What is said for an outcome the app does not know: the node's own message when it has one, and else that it is not known.
        public static func unknownOutcome(_ message: String?) -> String {
            guard let message, !message.isEmpty else { return unknownOutcome }
            return message
        }

        public static func queued(_ message: String?) -> String {
            "保存しました。組織のノードが休止中なので、起動したときに届きます。" + (message.map { " (\($0))" } ?? "")
        }
    }
}

extension Ja {
    /// Whether APNs takes the notices the node sends this phone, in the words of the web's card for a browser (`notices.os.push`), with APNs
    /// in the place of the browser's push service. The reason is the node's own text (the status and reason code APNs answered), never
    /// APNs' own words.
    public enum PushDelivery {
        public static func isFailing(_ when: String, _ reason: String) -> String {
            "このアプリへのプッシュ通知を、APNs は最後に受け付けませんでした（\(when)）: \(reason)。ノードは最大 1 日のあいだ再送します。失敗が続くときは、システムの通知の設定と、ノードの APNs の設定を確かめてください。"
        }

        public static func lastTaken(_ when: String) -> String { "最後に受け付けた通知は \(when) のものです。" }
        public static let neverTaken = "まだ 1 件も受け付けていません。"
    }
}

