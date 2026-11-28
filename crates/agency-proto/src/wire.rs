//! The size of a document as it travels: the JSON a node sends and reads, nulls and all, which is longer than its
//! canonical JSON (that leaves nulls out). A bound on what a peer may read is a bound on these bytes.

/// The bytes of `value` as a node sends it.
pub fn encoded_len<T: serde::Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(0, |bytes| bytes.len())
}

#[cfg(test)]
mod tests {
    use super::encoded_len;
    use crate::canonical::canonical_of;

    #[test]
    fn the_bytes_that_travel_count_the_nulls_that_canonical_json_leaves_out() {
        let value = serde_json::json!({ "department": null, "id": "alice" });
        assert_eq!(
            encoded_len(&value),
            r#"{"department":null,"id":"alice"}"#.len()
        );
        assert!(encoded_len(&value) > canonical_of(&value).unwrap().len());
    }
}
