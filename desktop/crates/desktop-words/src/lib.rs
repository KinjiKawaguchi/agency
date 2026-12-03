//! App-owned inbox wording, checked against the web's English and Japanese sources.
//! This crate has no GPUI, model or protocol dependency.
mod labels;
mod startup;
mod templates;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Words {
    English,
    Japanese,
}

#[cfg(test)]
mod tests {
    use super::Words;

    #[test]
    fn locales_keep_loading_failure_and_empty_distinct() {
        assert_eq!(Words::Japanese.loading(), "読み込み中です。");
        assert_eq!(Words::English.failed_title(), "Requests could not be read");
        assert_eq!(
            Words::Japanese.failed_title(),
            "リクエストを読み込めませんでした"
        );
        assert_eq!(Words::Japanese.empty_title(), "リクエストはありません");
        assert_eq!(Words::English.no_match_title(), "No request matches");
    }

    #[test]
    fn each_failed_read_has_its_own_reason_in_each_language() {
        for words in [Words::English, Words::Japanese] {
            let reasons = [
                words.failed_unreachable(),
                words.failed_refused(),
                words.failed_other(),
            ];
            let distinct: std::collections::BTreeSet<_> = reasons.iter().collect();
            assert_eq!(distinct.len(), 3, "{words:?}");
        }
        assert_eq!(
            Words::Japanese.failed_refused(),
            "ノードは、この端末にリクエストの一覧を渡しませんでした。"
        );
        assert!(!Words::Japanese.failed_other().is_ascii());
    }

    #[test]
    fn counts_distinguish_zero_one_and_many_in_each_language() {
        assert_eq!(Words::English.posts(0), "0 posts");
        assert_eq!(Words::English.posts(1), "1 post");
        assert_eq!(Words::English.posts(2), "2 posts");
        assert_eq!(Words::Japanese.posts(1), "投稿 1 件");
        assert_eq!(Words::Japanese.posts(2), "投稿 2 件");
        assert_eq!(Words::English.new_replies(1), "1 new reply");
        assert_eq!(Words::English.new_replies(2), "2 new replies");
        assert_eq!(Words::Japanese.new_replies(2), "新しい返信 2 件");
        assert_eq!(
            Words::Japanese.results(3, 12),
            "条件に合うリクエスト 3 件（全 12 件）"
        );
    }

    #[test]
    fn values_are_inserted_once_as_plain_text() {
        let value = "猫 {what} <b> & \"quotes\"";
        assert_eq!(
            Words::English.drop_condition(value),
            format!("Remove {value}")
        );
        assert_eq!(Words::Japanese.query(value), format!("「{value}」"));
        assert_eq!(Words::Japanese.org_all(value), format!("{value}（すべて）"));
    }
}
