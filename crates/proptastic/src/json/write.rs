//! A value written through serde into a model's JSON (E15): externally tagged, as serde's default
//! is; every integer an exact whole number, `i128` and `u128` too; a set marked by
//! [`super::set`] kept a set; a map's keys as strings.

use std::cell::Cell;
use std::fmt::Display;

use serde::Serialize;
use serde::ser::{self, Impossible};

use super::{Json, SET};

/// `value` as a model's JSON, or why serde couldn't write it.
pub(crate) fn written<T: Serialize + ?Sized>(value: &T) -> Result<Json, String> {
    value.serialize(Writer).map_err(|Refused(why)| why)
}

thread_local! {
    /// Whether the value being written leaves out a sum type's tags, as a spec's variables do.
    static UNTAGGED: Cell<bool> = const { Cell::new(false) };
}

/// `value` as a model's JSON without a sum type's tag, a variant with data as its data alone, as
/// a spec's variables are compared (the `tlaValues` binding, E30); or why serde couldn't write it.
pub(crate) fn untagged<T: Serialize + ?Sized>(value: &T) -> Result<Json, String> {
    let outer = UNTAGGED.with(|untagged| untagged.replace(true));
    let written = written(value);
    UNTAGGED.with(|untagged| untagged.set(outer));
    written
}

/// Why a value couldn't be written: what its `Serialize` said, or a map key that isn't a string,
/// a number, a boolean or a unit variant.
#[derive(Debug)]
pub(crate) struct Refused(String);

impl Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

impl ser::Error for Refused {
    fn custom<T: Display>(message: T) -> Self {
        Refused(message.to_string())
    }
}

/// Writes one value.
struct Writer;

/// A whole number as its digits.
fn whole(value: impl Display) -> Result<Json, Refused> {
    Ok(Json::Whole(value.to_string()))
}

/// `{"<variant>": value}`, or the value alone when the tags are left out.
fn tagged(variant: &str, value: Json) -> Json {
    if UNTAGGED.with(Cell::get) {
        return value;
    }
    Json::Object(vec![(variant.to_string(), value)])
}

impl ser::Serializer for Writer {
    type Ok = Json;
    type Error = Refused;
    type SerializeSeq = Items;
    type SerializeTuple = Items;
    type SerializeTupleStruct = Items;
    type SerializeTupleVariant = Items;
    type SerializeMap = Members;
    type SerializeStruct = Members;
    type SerializeStructVariant = Members;

    fn serialize_bool(self, v: bool) -> Result<Json, Refused> {
        Ok(Json::Bool(v))
    }

    fn serialize_i8(self, v: i8) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_i16(self, v: i16) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_i32(self, v: i32) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_i64(self, v: i64) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_i128(self, v: i128) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_u8(self, v: u8) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_u16(self, v: u16) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_u32(self, v: u32) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_u64(self, v: u64) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_u128(self, v: u128) -> Result<Json, Refused> {
        whole(v)
    }

    fn serialize_f32(self, v: f32) -> Result<Json, Refused> {
        Ok(Json::Float(f64::from(v)))
    }

    fn serialize_f64(self, v: f64) -> Result<Json, Refused> {
        Ok(Json::Float(v))
    }

    fn serialize_char(self, v: char) -> Result<Json, Refused> {
        Ok(Json::Text(v.to_string()))
    }

    fn serialize_str(self, v: &str) -> Result<Json, Refused> {
        Ok(Json::Text(v.to_string()))
    }

    /// Bytes as an array of whole numbers, as they'd be a `Vec<u8>`.
    fn serialize_bytes(self, v: &[u8]) -> Result<Json, Refused> {
        let bytes = v.iter().map(|byte| Json::Whole(byte.to_string()));
        Ok(Json::Array(bytes.collect()))
    }

    fn serialize_none(self) -> Result<Json, Refused> {
        Ok(Json::Null)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Json, Refused> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Json, Refused> {
        Ok(Json::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Json, Refused> {
        Ok(Json::Null)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<Json, Refused> {
        Ok(Json::Text(variant.to_string()))
    }

    /// What's inside, but marked a set when it's [`super::set`]'s.
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<Json, Refused> {
        match value.serialize(self)? {
            Json::Array(members) if name == SET => Ok(Json::Set(members)),
            inside => Ok(inside),
        }
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Json, Refused> {
        Ok(tagged(variant, value.serialize(self)?))
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Items, Refused> {
        Ok(Items::new(None))
    }

    fn serialize_tuple(self, _len: usize) -> Result<Items, Refused> {
        Ok(Items::new(None))
    }

    fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<Items, Refused> {
        Ok(Items::new(None))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Items, Refused> {
        Ok(Items::new(Some(variant)))
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Members, Refused> {
        Ok(Members::new(None))
    }

    fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Members, Refused> {
        Ok(Members::new(None))
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Members, Refused> {
        Ok(Members::new(Some(variant)))
    }
}

/// An array as it's written, and the variant it's tagged with, if it's a tuple variant's.
pub(crate) struct Items {
    variant: Option<&'static str>,
    items: Vec<Json>,
}

impl Items {
    fn new(variant: Option<&'static str>) -> Self {
        Self {
            variant,
            items: Vec::new(),
        }
    }

    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.items.push(value.serialize(Writer)?);
        Ok(())
    }

    fn done(self) -> Result<Json, Refused> {
        let array = Json::Array(self.items);
        Ok(match self.variant {
            Some(variant) => tagged(variant, array),
            None => array,
        })
    }
}

impl ser::SerializeSeq for Items {
    type Ok = Json;
    type Error = Refused;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.push(value)
    }

    fn end(self) -> Result<Json, Refused> {
        self.done()
    }
}

impl ser::SerializeTuple for Items {
    type Ok = Json;
    type Error = Refused;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.push(value)
    }

    fn end(self) -> Result<Json, Refused> {
        self.done()
    }
}

impl ser::SerializeTupleStruct for Items {
    type Ok = Json;
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.push(value)
    }

    fn end(self) -> Result<Json, Refused> {
        self.done()
    }
}

impl ser::SerializeTupleVariant for Items {
    type Ok = Json;
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.push(value)
    }

    fn end(self) -> Result<Json, Refused> {
        self.done()
    }
}

/// An object as it's written, the key of a map's entry waiting for its value, and the variant
/// it's tagged with, if it's a struct variant's.
pub(crate) struct Members {
    variant: Option<&'static str>,
    members: Vec<(String, Json)>,
    key: Option<String>,
}

impl Members {
    fn new(variant: Option<&'static str>) -> Self {
        Self {
            variant,
            members: Vec::new(),
            key: None,
        }
    }

    fn field<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) -> Result<(), Refused> {
        self.members
            .push((key.to_string(), value.serialize(Writer)?));
        Ok(())
    }

    fn done(self) -> Result<Json, Refused> {
        let object = Json::Object(self.members);
        Ok(match self.variant {
            Some(variant) => tagged(variant, object),
            None => object,
        })
    }
}

impl ser::SerializeMap for Members {
    type Ok = Json;
    type Error = Refused;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Refused> {
        self.key = Some(key.serialize(Key)?);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        let key = self.key.take().unwrap_or_default();
        self.field(&key, value)
    }

    fn end(self) -> Result<Json, Refused> {
        self.done()
    }
}

impl ser::SerializeStruct for Members {
    type Ok = Json;
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        self.field(key, value)
    }

    fn end(self) -> Result<Json, Refused> {
        self.done()
    }
}

impl ser::SerializeStructVariant for Members {
    type Ok = Json;
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        self.field(key, value)
    }

    fn end(self) -> Result<Json, Refused> {
        self.done()
    }
}

/// Writes a map's key as the string it is in an object: a string as it is, a whole number in
/// decimal, a boolean as `true` or `false`, a `char` as itself and a unit variant by its name, as
/// decision 33 pins them; a newtype around one as what's inside. Any other key is refused.
struct Key;

/// The refusal of a map key of a type no edition writes the same way.
fn unkeyed<T>(what: &str) -> Result<T, Refused> {
    Err(Refused(format!(
        "a map's key is written as a string, a number or an enum's name, not {what}"
    )))
}

impl ser::Serializer for Key {
    type Ok = String;
    type Error = Refused;
    type SerializeSeq = Impossible<String, Refused>;
    type SerializeTuple = Impossible<String, Refused>;
    type SerializeTupleStruct = Impossible<String, Refused>;
    type SerializeTupleVariant = Impossible<String, Refused>;
    type SerializeMap = Impossible<String, Refused>;
    type SerializeStruct = Impossible<String, Refused>;
    type SerializeStructVariant = Impossible<String, Refused>;

    fn serialize_bool(self, v: bool) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_i8(self, v: i8) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_i16(self, v: i16) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_i32(self, v: i32) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_i64(self, v: i64) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_i128(self, v: i128) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_u8(self, v: u8) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_u16(self, v: u16) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_u32(self, v: u32) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_u64(self, v: u64) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_u128(self, v: u128) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_f32(self, _v: f32) -> Result<String, Refused> {
        unkeyed("a floating point number")
    }

    fn serialize_f64(self, _v: f64) -> Result<String, Refused> {
        unkeyed("a floating point number")
    }

    fn serialize_char(self, v: char) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_str(self, v: &str) -> Result<String, Refused> {
        Ok(v.to_string())
    }

    fn serialize_bytes(self, _v: &[u8]) -> Result<String, Refused> {
        unkeyed("bytes")
    }

    fn serialize_none(self) -> Result<String, Refused> {
        unkeyed("None")
    }

    fn serialize_some<T: Serialize + ?Sized>(self, _value: &T) -> Result<String, Refused> {
        unkeyed("an Option")
    }

    fn serialize_unit(self) -> Result<String, Refused> {
        unkeyed("()")
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<String, Refused> {
        unkeyed(name)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<String, Refused> {
        Ok(variant.to_string())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<String, Refused> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _value: &T,
    ) -> Result<String, Refused> {
        unkeyed(variant)
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Refused> {
        unkeyed("a list")
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Refused> {
        unkeyed("a tuple")
    }

    fn serialize_tuple_struct(
        self,
        name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Refused> {
        unkeyed(name)
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Refused> {
        unkeyed(variant)
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Refused> {
        unkeyed("a map")
    }

    fn serialize_struct(
        self,
        name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Refused> {
        unkeyed(name)
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Refused> {
        unkeyed(variant)
    }
}
