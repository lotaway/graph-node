### Goal
Reduce database storage usage by stripping redundant fields from block data before writing to the `blocks` table (`data` column). Target: ~40% reduction for Ethereum blocks.

### Approach Over Time

Alloy's `Block<AnyTransaction>` has `AnyTransaction` deeply embedded in the type hierarchy — changing it would conflict with Firehose codec, WASM ABI, and every upstream sync. So `LightTransaction` at the type level was abandoned. Instead:

- **Receipts**: A custom `StoreTransactionReceipt` struct (alloy-native serde, no generic parameter) replaces `AnyTransactionReceiptBare` for DB storage only. ~170 bytes saved per receipt by dropping `from`/`to`/`effectiveGasPrice`/`blobGasUsed`/`blobGasPrice`/`type`. WASM gets a dedicated `ToAscObj` impl. New file pattern: `store_receipt.rs` to minimize diffs in existing files.
- **Transactions (LightTransaction)**: Redesigned as a JSON-level strip instead of type-level change. Before `json::to_value()` in `BlockFinality::data()`, signature fields (`r`/`s`), block-redundant fields (`blockHash`/`blockNumber`/`transactionIndex`/`effectiveGasPrice`/`blockTimestamp`), and EIP-specific fields are removed. On read-back in `CachedBlock::from_json()`, dummy values are patched before `serde_json::from_value()`. Zero type changes, zero diff against upstream type system.

### Principle for New Code
To minimize merge conflicts on upstream sync:
- All new structs/functions live in **new files** (e.g. `store_receipt.rs`), not bolted onto existing files
- Existing files get only the minimal import/type-reference changes necessary
- The `graph/src/components/ethereum/types.rs` diff went from +121 lines to +5/-5 lines after extracting `store_receipt.rs`

### Docker/Config
All changes are purely for China mainland usability: APT/TUNA mirrors, Rustup USTC mirrors, Go proxy, docker-compose refactor with env-var configuration, multi-RPC support in the start script, Cargo.lock removal.
