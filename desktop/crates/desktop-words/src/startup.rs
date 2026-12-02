use crate::Words;

// Native apps and home nodes are released separately. These notices have no web equivalent.
impl Words {
    pub const fn startup_checking(self) -> &'static str {
        match self {
            Self::English => "Checking the home node…",
            Self::Japanese => "ホームノードを確認しています。",
        }
    }

    pub const fn startup_failed(self) -> &'static str {
        match self {
            Self::English => "The home node could not be checked.",
            Self::Japanese => "ホームノードを確認できませんでした。",
        }
    }

    pub const fn startup_compatible(self) -> &'static str {
        match self {
            Self::English => "The app and home node use compatible versions.",
            Self::Japanese => "アプリとホームノードのバージョンに互換性があります。",
        }
    }

    pub const fn startup_unreported(self) -> &'static str {
        match self {
            Self::English => "This home node does not report app compatibility.",
            Self::Japanese => "このホームノードは、アプリとの互換性を知らせません。",
        }
    }

    pub const fn update_app(self) -> &'static str {
        match self {
            Self::English => "This app is too old to use the home node. Update the app.",
            Self::Japanese => {
                "アプリが古いため、ホームノードと通信できません。アプリを更新してください。"
            }
        }
    }

    pub const fn update_node(self) -> &'static str {
        match self {
            Self::English => {
                "The home node is too old for this app. Ask the node's owner to update it."
            }
            Self::Japanese => {
                "ホームノードが古いため、このアプリは通信できません。ノードの管理者に伝えてください。"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    #[test]
    fn japanese_update_notices_match_apple_without_assuming_node_ownership() {
        let apple = include_str!(
            "../../../../apple/AgencyKit/Sources/AgencyModel/Wording/JaCompatibility.swift"
        );
        for (key, words) in [
            ("appTooOld", Words::Japanese.update_app()),
            ("nodeTooOldForGuest", Words::Japanese.update_node()),
        ] {
            assert!(apple.contains(&format!("let {key} = \"{words}\"")));
        }
        assert_eq!(
            Words::English.update_node(),
            "The home node is too old for this app. Ask the node's owner to update it."
        );
    }
}
