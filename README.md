# Reclaim Protocol - NEAR Smart Contract

A NEAR smart contract for verifying cryptographic proofs with witness attestation. This contract enables decentralized verification of claims signed by authorized witnesses.

## Overview

The Reclaim Protocol allows users to verify proofs that have been attested by a set of witnesses. The contract:

- Manages **epochs** - time periods with specific witness configurations
- Verifies **ECDSA signatures** from witnesses using secp256k1 curve
- Uses **deterministic witness selection** based on claim data to ensure consistency
- Implements **access control** for administrative operations

## Deployments

| Network | Address | Explorer |
|:--------|:--------|:---------|
| NEAR Testnet | `reclaim-protocol.testnet` | [View on NearBlocks](https://testnet.nearblocks.io/address/reclaim-protocol.testnet) |
| NEAR Mainnet | `reclaim-protocol-mainnet.near` | [View on NearBlocks](https://nearblocks.io/address/reclaim-protocol-mainnet.near) |

## Contract API

### Initialization

#### `init()`
Initializes the contract. The caller becomes the contract owner.

```bash
near call <contract-id> init --accountId <owner-account>
```

### Owner Methods

#### `add_epoch(minimum_witness_for_claim_creation, epoch_start, epoch_end, witnesses)`
Creates a new epoch with the specified witness configuration.

**Parameters:**
- `minimum_witness_for_claim_creation`: Number of witnesses required to validate a claim (must be > 0)
- `epoch_start`: Epoch start timestamp (must be < epoch_end)
- `epoch_end`: Epoch end timestamp
- `witnesses`: Array of witness objects with `address` and `host` fields

```bash
near call <contract-id> add_epoch '{
  "minimum_witness_for_claim_creation": 1,
  "epoch_start": 1700000000,
  "epoch_end": 1800000000,
  "witnesses": [
    {"address": "244897572368eadf65bfbc5aec98d8e5443a9072", "host": "https://witness.example.com"}
  ]
}' --accountId <owner-account>
```

### View Methods

#### `get_epoch_by_id(epoch_id)`
Returns epoch configuration by ID, or `null` if not found.

```bash
near view <contract-id> get_epoch_by_id '{"epoch_id": "1"}'
```

### Public Methods

#### `verify_proof(proof)`
Verifies a proof against the stored epoch configuration.

**Parameters:**
- `proof`: Object containing `claimInfo` and `signedClaim`

**Returns:** `Ok(())` on success, or an error string on failure.

**Possible Errors:**
- `"Epoch Not Found"` - The specified epoch doesn't exist
- `"Identifier Mismatch"` - Claim info hash doesn't match identifier
- `"Witness count mismatch"` - Wrong number of signatures
- `"Invalid Signature"` - Signer not in expected witness set
- Signature recovery errors (invalid hex, recovery ID, etc.)

```bash
near call <contract-id> verify_proof '{
  "proof": {
    "claimInfo": {
      "provider": "http",
      "parameters": "{...}",
      "context": "{...}"
    },
    "signedClaim": {
      "claim": {
        "identifier": "<keccak256-hash>",
        "owner": "<ethereum-address>",
        "epoch": 1,
        "timestampS": 1710157447
      },
      "signatures": ["<ecdsa-signature-hex>"]
    }
  }
}' --accountId <any-account> --gas 300000000000000
```

## Development

### Prerequisites

- Rust 1.86.0 (required for NEAR VM compatibility)
- [cargo-near](https://github.com/near/cargo-near)

### Setup

```bash
# Set Rust 1.86 for this project
rustup override set 1.86

# Install WASM target
rustup target add wasm32-unknown-unknown

# Install cargo-near
cargo install cargo-near
```

### Build

```bash
cargo near build non-reproducible-wasm
```

The compiled contract will be at `target/near/reclaim_near_contract.wasm`.

### Test

```bash
# Run all tests (unit + integration)
cargo test

# Run only unit tests
cargo test --lib

# Run only integration tests
cargo test --test test_calls
```

### Lint

```bash
cargo clippy
```

### Deploy

```bash
# Deploy to testnet
cargo near deploy <account-id> --network testnet

# Deploy to mainnet
cargo near deploy <account-id> --network mainnet
```

## Architecture

```
src/
├── lib.rs      # Contract entry point, epoch management, proof verification
├── claims.rs   # Claim structures, ECDSA signature recovery
└── state.rs    # Epoch and Witness data structures
```

### Data Structures

**Epoch**: A time period with witness configuration
```rust
struct Epoch {
    id: u64,
    timestamp_start: u64,
    timestamp_end: u64,
    minimum_witness_for_claim_creation: u128,
    witnesses: Vec<Witness>,
}
```

**Witness**: An authorized signer
```rust
struct Witness {
    address: String,  // Ethereum address (without 0x prefix)
    host: String,     // Witness service URL
}
```

**Proof**: A claim with signatures
```rust
struct Proof {
    claimInfo: ClaimInfo,      // Provider, parameters, context
    signedClaim: SignedClaim,  // Claim data + signatures
}
```

### Verification Flow

1. Look up epoch by ID from the proof
2. Hash `claimInfo` and verify it matches `claim.identifier`
3. Deterministically select required witnesses using SHA256-seeded selection
4. Recover signer addresses from ECDSA signatures
5. Verify all recovered signers are in the expected witness set

## Security Considerations

- Only the contract owner can add epochs
- Witness selection is deterministic based on claim data (prevents witness shopping)
- ECDSA signature recovery uses the secp256k1 curve (Ethereum-compatible)
- All signature validation errors return descriptive error messages

## Resources

- [cargo-near](https://github.com/near/cargo-near) - NEAR smart contract toolkit
- [NEAR CLI](https://near.cli.rs) - Command line interface
- [NEAR Rust SDK](https://docs.near.org/sdk/rust/introduction)
- [NEAR Documentation](https://docs.near.org)
- [Reclaim Protocol](https://reclaimprotocol.org)
