use serde_json::Value;

pub fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../../testdata/vectors.json")).unwrap()
}

pub fn text(value: &Value, field: &str) -> String {
    value[field].as_str().unwrap().to_owned()
}
