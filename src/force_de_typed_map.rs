use core::marker::PhantomData;

use alloc::collections::BTreeMap;
use serde::{Deserialize, Deserializer, de};

#[derive(Clone, Debug)]
pub struct ForceDeTypedMap<K, V>(pub BTreeMap<K, V>);

impl<'de, K: Deserialize<'de> + Ord, V: Deserialize<'de>> Deserialize<'de>
    for ForceDeTypedMap<K, V>
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let (map, error) = parse_entries(deserializer)?;
        match error {
            Some(e) if map.is_empty() => Err(e),
            _ => Ok(ForceDeTypedMap(map)),
        }
    }
}

/// The entries of a map that parse, even when none do. For a caller that checks
/// by other means that nothing it needs was dropped.
pub(crate) fn kept_entries<'de, D, K, V>(deserializer: D) -> Result<ForceDeTypedMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
{
    parse_entries(deserializer).map(|(map, _)| ForceDeTypedMap(map))
}

type Entries<K, V, E> = (BTreeMap<K, V>, Option<E>);

/// The entries that parse, and the first error among those that didn't.
fn parse_entries<'de, D, K, V>(deserializer: D) -> Result<Entries<K, V, D::Error>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
{
    struct MyVisitor<K, V, E>(PhantomData<(K, V, E)>);
    impl<'de, K, V, E> de::Visitor<'de> for MyVisitor<K, V, E>
    where
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
        E: de::Error,
    {
        type Value = (BTreeMap<K, V>, Option<E>);

        fn expecting(&self, formatter: &mut alloc::fmt::Formatter<'_>) -> alloc::fmt::Result {
            formatter.write_str("a ForceDeTypedMap")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: de::MapAccess<'de>,
        {
            let mut m = BTreeMap::new();

            let mut first_error = None;
            while let Some(k) = map.next_key()? {
                match map.next_value() {
                    Ok(v) => {
                        m.insert(k, v);
                    }
                    Err(e) if first_error.is_none() => {
                        first_error = Some(E::custom(e));
                    }
                    Err(_) => (),
                }
            }

            Ok((m, first_error))
        }
    }
    deserializer.deserialize_map(MyVisitor::<K, V, D::Error>(PhantomData))
}
