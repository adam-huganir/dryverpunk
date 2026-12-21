//! serde helpers for the JSON chunks.

use serde::{Serialize, Serializer};

/// `(key, value)` pairs as a JSON object, in their order.
pub fn ordered_map<P, K, V, S>(pairs: &P, serializer: S) -> Result<S::Ok, S::Error>
where
    P: AsRef<[(K, V)]> + ?Sized,
    K: Serialize,
    V: Serialize,
    S: Serializer,
{
    serializer.collect_map(pairs.as_ref().iter().map(|(k, v)| (k, v)))
}

/// `(key, value)` pairs that serialize as a JSON object, in their order.
pub struct Pairs<'a, K, V>(pub &'a [(K, V)]);

impl<K: Serialize, V: Serialize> Serialize for Pairs<'_, K, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ordered_map(self.0, serializer)
    }
}

#[cfg(test)]
mod tests {
    #[derive(serde::Serialize)]
    struct Pairs(#[serde(serialize_with = "super::ordered_map")] Vec<(String, u64)>);

    #[test]
    fn pairs_keep_their_order() {
        let pairs = Pairs(vec![("b".into(), 1), ("a".into(), 2)]);
        assert_eq!(serde_json::to_string(&pairs).unwrap(), r#"{"b":1,"a":2}"#);
    }
}
