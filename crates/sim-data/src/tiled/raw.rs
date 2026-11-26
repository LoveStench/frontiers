//! The parts of Tiled's JSON map format that ship layouts use.

use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Debug, Deserialize)]
pub struct RawMap {
    pub width: u32,
    pub height: u32,
    pub tilewidth: u32,
    pub tileheight: u32,
    pub orientation: String,
    #[serde(default)]
    pub infinite: bool,
    #[serde(default)]
    pub properties: Vec<RawProp>,
    pub layers: Vec<RawLayer>,
}

#[derive(Debug, Deserialize)]
pub struct RawLayer {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub data: Vec<u32>,
    #[serde(default)]
    pub objects: Vec<RawObject>,
}

#[derive(Debug, Deserialize)]
pub struct RawObject {
    #[serde(default)]
    pub name: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub polyline: Vec<RawPoint>,
    #[serde(default)]
    pub properties: Vec<RawProp>,
}

#[derive(Debug, Deserialize)]
pub struct RawPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Deserialize)]
pub struct RawProp {
    pub name: String,
    pub value: serde_json::Value,
}

fn find<'a>(props: &'a [RawProp], name: &str) -> Option<&'a serde_json::Value> {
    props.iter().find(|p| p.name == name).map(|p| &p.value)
}

impl RawMap {
    /// A string custom property on the map.
    pub fn prop_str(&self, name: &str) -> Option<&str> {
        find(&self.properties, name).and_then(serde_json::Value::as_str)
    }
}

impl RawObject {
    /// A string custom property.
    pub fn prop_str(&self, name: &str) -> Option<&str> {
        find(&self.properties, name).and_then(serde_json::Value::as_str)
    }

    /// An integer custom property.
    pub fn prop_int(&self, name: &str) -> Option<i64> {
        find(&self.properties, name).and_then(serde_json::Value::as_i64)
    }

    /// A required string custom property.
    pub fn req_str(&self, name: &str) -> Result<&str, String> {
        self.prop_str(name)
            .ok_or_else(|| format!("needs a string property `{name}`"))
    }

    /// A required custom property naming one of an enum's snake_case values.
    pub fn req_enum<T: DeserializeOwned>(&self, name: &str) -> Result<T, String> {
        let value = self.req_str(name)?;
        serde_json::from_value(serde_json::Value::String(value.to_owned()))
            .map_err(|_| format!("property `{name}` has an unknown value `{value}`"))
    }
}
