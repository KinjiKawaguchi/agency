//! Canonical encoding for the proof's two u8 bodies; other shapes are outside its bounds.
use serde::ser::{Error, Impossible, Serialize, Serializer};

type Result = serde_json::Result<String>;
type Rejected = Impossible<String, serde_json::Error>;

pub(super) fn canonical<T: Serialize>(body: &T) -> Result {
    body.serialize(SmallBody)
}

struct SmallBody;

macro_rules! reject_scalar {
    ($($method:ident($value:ty)),+ $(,)?) => {
        $(fn $method(self, _: $value) -> Result { Err(Error::custom("outside proof bounds")) })+
    };
}

impl Serializer for SmallBody {
    type Ok = String;
    type Error = serde_json::Error;
    type SerializeSeq = Rejected;
    type SerializeTuple = Rejected;
    type SerializeTupleStruct = Rejected;
    type SerializeTupleVariant = Rejected;
    type SerializeMap = Rejected;
    type SerializeStruct = Rejected;
    type SerializeStructVariant = Rejected;

    fn serialize_u8(self, body: u8) -> Result {
        assert!(body <= 1);
        Ok(if body == 0 { "0" } else { "1" }.into())
    }

    reject_scalar!(
        serialize_bool(bool),
        serialize_i8(i8),
        serialize_i16(i16),
        serialize_i32(i32),
        serialize_i64(i64),
        serialize_u16(u16),
        serialize_u32(u32),
        serialize_u64(u64),
        serialize_f32(f32),
        serialize_f64(f64),
        serialize_char(char),
        serialize_str(&str),
        serialize_bytes(&[u8])
    );

    fn serialize_none(self) -> Result {
        Err(Error::custom("outside proof bounds"))
    }
    fn serialize_unit(self) -> Result {
        self.serialize_none()
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result {
        self.serialize_none()
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Result {
        self.serialize_none()
    }
    fn serialize_some<T: ?Sized + Serialize>(self, _: &T) -> Result {
        self.serialize_none()
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _: &'static str, _: &T) -> Result {
        self.serialize_none()
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result {
        self.serialize_none()
    }
    fn serialize_seq(self, _: Option<usize>) -> serde_json::Result<Rejected> {
        Err(Error::custom("outside proof bounds"))
    }
    fn serialize_tuple(self, _: usize) -> serde_json::Result<Rejected> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> serde_json::Result<Rejected> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> serde_json::Result<Rejected> {
        self.serialize_seq(None)
    }
    fn serialize_map(self, _: Option<usize>) -> serde_json::Result<Rejected> {
        self.serialize_seq(None)
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> serde_json::Result<Rejected> {
        self.serialize_seq(None)
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> serde_json::Result<Rejected> {
        self.serialize_seq(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_stub_encodes_only_its_two_bounded_bodies() {
        assert_eq!(canonical(&0u8).unwrap(), "0");
        assert_eq!(canonical(&1u8).unwrap(), "1");
        for value in [2u8, 255] {
            assert!(std::panic::catch_unwind(|| canonical(&value)).is_err());
        }
    }

    #[test]
    fn message_stub_refuses_unmodeled_shapes() {
        assert!(SmallBody.serialize_none().is_err());
        assert!(SmallBody.serialize_unit().is_err());
        assert!(SmallBody.serialize_unit_struct("A").is_err());
        assert!(SmallBody.serialize_unit_variant("A", 0, "B").is_err());
        assert!(SmallBody.serialize_some(&0u8).is_err());
        assert!(SmallBody.serialize_newtype_struct("A", &0u8).is_err());
        assert!(SmallBody
            .serialize_newtype_variant("A", 0, "B", &0u8)
            .is_err());
        assert!(SmallBody.serialize_seq(None).is_err());
        assert!(SmallBody.serialize_tuple(0).is_err());
        assert!(SmallBody.serialize_tuple_struct("A", 0).is_err());
        assert!(SmallBody.serialize_tuple_variant("A", 0, "B", 0).is_err());
        assert!(SmallBody.serialize_map(None).is_err());
        assert!(SmallBody.serialize_struct("A", 0).is_err());
        assert!(SmallBody.serialize_struct_variant("A", 0, "B", 0).is_err());
    }

    #[test]
    fn message_stub_refuses_other_scalar_types() {
        assert!(canonical(&true).is_err());
        assert!(canonical(&0i8).is_err());
        assert!(canonical(&0i16).is_err());
        assert!(canonical(&0i32).is_err());
        assert!(canonical(&0i64).is_err());
        assert!(canonical(&0u16).is_err());
        assert!(canonical(&0u32).is_err());
        assert!(canonical(&0u64).is_err());
        assert!(canonical(&0f32).is_err());
        assert!(canonical(&0f64).is_err());
        assert!(canonical(&'a').is_err());
        assert!(canonical(&"a").is_err());
        assert!(SmallBody.serialize_bytes(&[]).is_err());
    }
}
