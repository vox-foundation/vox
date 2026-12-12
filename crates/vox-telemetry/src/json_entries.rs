//! A duplicate-key-safe reader for the top-level entries of a JSON object, shared by the row
//! validators that must see a shadowed first value (`serde_json::Map` would keep only the last).

/// Top-level object entries in source order; unlike `serde_json::Map`, duplicates survive.
pub(crate) struct ObjectEntries(pub(crate) Vec<(String, serde_json::Value)>);

impl<'de> serde::Deserialize<'de> for ObjectEntries {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ObjectEntries;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<ObjectEntries, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(ObjectEntries(entries))
            }
        }
        d.deserialize_map(V)
    }
}
