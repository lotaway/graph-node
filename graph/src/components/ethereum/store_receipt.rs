use alloy::{
    network::ReceiptResponse,
    primitives::{Address, B256, Bloom},
    rpc::types::Log,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::Arc;

use super::types::AnyTransactionReceiptBare;

/// A streamlined transaction receipt for storage, omitting fields that are
/// redundant for indexing (from, to, effective_gas_price, blob fields).
///
/// Also omits the `AnyReceiptEnvelope` inner enum hierarchy (and its `type` serde tag),
/// saving both storage space and deserialization complexity.
///
/// Backward-compatible with old JSON format — unknown fields are ignored
/// and `status` accepts both hex-quantity strings and bare `bool`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreTransactionReceipt {
    pub transaction_hash: B256,
    pub transaction_index: u64,
    pub block_hash: Option<B256>,
    pub block_number: Option<u64>,
    #[serde(with = "alloy::serde::quantity")]
    pub gas_used: u64,
    #[serde(with = "alloy::serde::quantity")]
    pub cumulative_gas_used: u64,
    pub contract_address: Option<Address>,
    pub logs: Vec<Log>,
    #[serde(with = "serde_status")]
    pub status: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<B256>,
    pub logs_bloom: Bloom,
}

impl StoreTransactionReceipt {
    pub fn logs(&self) -> &[Log] {
        &self.logs
    }

    pub fn status(&self) -> bool {
        self.status
    }
}

/// Accepts both `"0x1"` / `"0x0"` (old alloy quantity format) and `true` / `false`
/// (new bool format) for the receipt `status` field.
mod serde_status {
    use super::*;

    pub fn serialize<S>(value: &bool, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_bool(*value)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<bool, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct BoolOrQuantity;
        impl<'de> serde::de::Visitor<'de> for BoolOrQuantity {
            type Value = bool;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("bool or hex quantity string")
            }

            fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<bool, E> {
                Ok(v)
            }

            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<bool, E> {
                if s.len() < 2 || &s[..2] != "0x" {
                    return Err(serde::de::Error::invalid_value(
                        serde::de::Unexpected::Str(s),
                        &self,
                    ));
                }
                let val = u64::from_str_radix(&s[2..], 16).map_err(|_| {
                    serde::de::Error::invalid_value(serde::de::Unexpected::Str(s), &self)
                })?;
                Ok(val != 0)
            }
        }
        deserializer.deserialize_any(BoolOrQuantity)
    }
}

impl From<AnyTransactionReceiptBare> for StoreTransactionReceipt {
    fn from(r: AnyTransactionReceiptBare) -> Self {
        StoreTransactionReceipt {
            transaction_hash: r.transaction_hash,
            transaction_index: r.transaction_index.unwrap_or(0),
            block_hash: r.block_hash,
            block_number: r.block_number,
            gas_used: r.gas_used,
            cumulative_gas_used: r.cumulative_gas_used(),
            contract_address: r.contract_address,
            logs: r.logs().to_vec(),
            status: r.status(),
            root: r.state_root(),
            logs_bloom: r.inner.bloom(),
        }
    }
}

/// Filters out empty-log receipts and converts to `StoreTransactionReceipt`.
///
/// Receipts with no logs are irrelevant for subgraph indexing and account for
/// a large portion of storage. Use this after fetching receipts from the chain.
pub fn filter_and_convert_receipts(
    receipts: Vec<Arc<AnyTransactionReceiptBare>>,
) -> Vec<Arc<StoreTransactionReceipt>> {
    receipts
        .into_iter()
        .filter(|r| !r.logs().is_empty())
        .map(|r| Arc::new(StoreTransactionReceipt::from((*r).clone())))
        .collect()
}
