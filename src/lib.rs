use near_sdk::json_types::U64;
use near_sdk::store::LookupMap;
use near_sdk::{env, log, near, require, AccountId, PanicOnDefault};

mod claims;
mod state;

use claims::*;
use state::{Epoch, Witness};
use utils::*;

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Reclaim {
    owner_id: AccountId,
    current_epoch: u64,
    epochs: LookupMap<U64, Epoch>,
}

#[near]
impl Reclaim {
    #[init]
    pub fn init() -> Self {
        Self {
            owner_id: env::predecessor_account_id(),
            current_epoch: 0,
            epochs: LookupMap::new(b"reclaim_epochs".to_vec()),
        }
    }

    pub fn add_epoch(
        &mut self,
        minimum_witness_for_claim_creation: u128,
        epoch_start: u64,
        epoch_end: u64,
        witnesses: Vec<Witness>,
    ) {
        require!(
            env::predecessor_account_id() == self.owner_id,
            "Only the owner can add epochs"
        );
        require!(
            epoch_start < epoch_end,
            "Epoch start must be less than epoch end"
        );
        require!(
            minimum_witness_for_claim_creation > 0,
            "Minimum witness for claim creation must be positive"
        );
        self.current_epoch += 1;
        let epoch = Epoch {
            id: self.current_epoch,
            timestamp_start: epoch_start,
            timestamp_end: epoch_end,
            minimum_witness_for_claim_creation,
            witnesses,
        };
        self.epochs
            .insert(U64::from(self.current_epoch), epoch.clone());

        // log!("Adding epoch: {:?}", epoch);
    }

    pub fn get_epoch_by_id(&self, epoch_id: U64) -> Option<&Epoch> {
        self.epochs.get(&epoch_id)
    }

    #[handle_result]
    pub fn verify_proof(&self, proof: Proof) -> Result<(), &'static str> {
        let epoch_id = U64::from(proof.signedClaim.claim.epoch);
        let epoch = self.epochs.get(&epoch_id).ok_or("Epoch Not Found")?;

        let hashed = proof.claimInfo.hash();
        if hashed != proof.signedClaim.claim.identifier {
            return Err("Identifier Mismatch");
        }

        let expected_witnesses =
            fetch_witness_for_claim(epoch, &proof.signedClaim.claim.identifier, 0_u64);
        let expected_witness_addresses = Witness::get_addresses(&expected_witnesses);

        let signed_witnesses = proof.signedClaim.recover_signers_of_signed_claim()?;

        if expected_witness_addresses.len() != signed_witnesses.len() {
            return Err("Witness count mismatch");
        }

        log!("Signed Witnesses: {:?}", signed_witnesses);
        log!("Expected Witnesses: {:?}", expected_witness_addresses);

        // Ensure every recovered signer is in the expected witness set
        for signed in &signed_witnesses {
            if !expected_witness_addresses.contains(signed) {
                return Err("Invalid Signature");
            }
        }

        Ok(())
    }
}

mod utils {
    use super::*;

    fn generate_random_seed(bytes: &[u8], offset: usize) -> u32 {
        let hash_slice = &bytes[offset..offset + 4];
        let mut seed = 0u32;
        for (i, &byte) in hash_slice.iter().enumerate() {
            seed |= u32::from(byte) << (i * 8);
        }
        seed
    }

    pub fn fetch_witness_for_claim(
        epoch: &Epoch,
        identifier: &str,
        timestamp: u64,
    ) -> Vec<Witness> {
        let witness_count = epoch.witnesses.len();
        if witness_count == 0 {
            return vec![];
        }

        let required_witnesses: usize = epoch.minimum_witness_for_claim_creation as usize;
        let mut selected_witnesses = Vec::with_capacity(required_witnesses);

        // Create a deterministic hash from claim parameters
        let hash_str = format!(
            "{}\n{}\n{}\n{}",
            hex::encode(identifier),
            epoch.minimum_witness_for_claim_creation,
            timestamp,
            epoch.id
        );
        let hash_result = env::sha256(hash_str.as_bytes());

        let mut byte_offset = 0;
        for _ in 0..required_witnesses {
            let random_seed = generate_random_seed(&hash_result, byte_offset) as usize;
            let witness_index = random_seed % witness_count;
            if let Some(witness) = epoch.witnesses.get(witness_index) {
                selected_witnesses.push(witness.clone());
            }
            byte_offset = (byte_offset + 4) % hash_result.len();
        }

        selected_witnesses
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_default_epoch_is_none() {
        let contract = Reclaim::init();
        assert!(contract.get_epoch_by_id(U64::from(1)).is_none());
    }

    #[test]
    fn add_epoch() {
        let mut contract = Reclaim::init();
        let witnesses = vec![
            Witness {
                address: "test1.testnet".to_string(),
                host: "test1.testnet".to_string(),
            },
            Witness {
                address: "test2.testnet".to_string(),
                host: "test2.testnet".to_string(),
            },
        ];
        contract.add_epoch(1, 10000, 20000, witnesses);

        assert!(contract.get_epoch_by_id(U64::from(1)).is_some());

        let new_added_epoch = contract.get_epoch_by_id(U64::from(1)).unwrap();

        assert_eq!(new_added_epoch.id, 1);
        assert_eq!(new_added_epoch.witnesses.len(), 2);
        assert_eq!(new_added_epoch.witnesses[0].address, "test1.testnet");
        assert_eq!(new_added_epoch.witnesses[0].host, "test1.testnet");
        assert_eq!(new_added_epoch.minimum_witness_for_claim_creation, 1);
        assert_eq!(new_added_epoch.timestamp_start, 10000);
        assert_eq!(new_added_epoch.timestamp_end, 20000);
    }

    #[test]
    fn verify_proof() {
        let mut contract = Reclaim::init();
        let witnesses = vec![Witness {
            address: "244897572368eadf65bfbc5aec98d8e5443a9072".to_string(),
            host: "test1.testnet".to_string(),
        }];
        contract.add_epoch(1, 10000, 20000, witnesses);

        let claim_info = ClaimInfo {
            provider: "http".to_string(),
            parameters:"{\"body\":\"\",\"geoLocation\":\"in\",\"method\":\"GET\",\"responseMatches\":[{\"type\":\"contains\",\"value\":\"_steamid\\\">Steam ID: 76561199632643233</div>\"}],\"responseRedactions\":[{\"jsonPath\":\"\",\"regex\":\"_steamid\\\">Steam ID: (.*)</div>\",\"xPath\":\"id(\\\"responsive_page_template_content\\\")/div[@class=\\\"page_header_ctn\\\"]/div[@class=\\\"page_content\\\"]/div[@class=\\\"youraccount_steamid\\\"]\"}],\"url\":\"https://store.steampowered.com/account/\"}".to_string(),
            context: "{\"contextAddress\":\"user's address\",\"contextMessage\":\"for acmecorp.com on 1st january\"}".to_string()
        };

        let complete_claim_data = CompleteClaimData {
            identifier: "531322a6c34e5a71296a5ee07af13f0c27b5b1e50616f816374aff6064daaf55"
                .to_string(),
            owner: "e4c20c9f558160ec08106de300326f7e9c73fb7f".to_string(),
            epoch: 1,
            timestampS: 1710157447,
        };

        let sig = "52e2a591f51351c1883559f8b6c6264b9cb5984d0b7ccc805078571242166b357994460a1bf8f9903c4130f67d358d7d6e9a52df9a38c51db6a10574b946884c1b".to_string();
        let mut sigs = Vec::new();
        sigs.push(sig);

        let signed_claim = SignedClaim {
            claim: complete_claim_data,
            signatures: sigs,
        };

        let proof = Proof {
            claimInfo: claim_info,
            signedClaim: signed_claim,
        };

        contract.verify_proof(proof).unwrap();
    }

    #[test]
    fn verify_proof_epoch_not_found() {
        let contract = Reclaim::init();

        let claim_info = ClaimInfo {
            provider: "http".to_string(),
            parameters: "{}".to_string(),
            context: "{}".to_string(),
        };

        let complete_claim_data = CompleteClaimData {
            identifier: "abc123".to_string(),
            owner: "owner".to_string(),
            epoch: 999, // Non-existent epoch
            timestampS: 1710157447,
        };

        let signed_claim = SignedClaim {
            claim: complete_claim_data,
            signatures: vec!["00".repeat(65)],
        };

        let proof = Proof {
            claimInfo: claim_info,
            signedClaim: signed_claim,
        };

        let result = contract.verify_proof(proof);
        assert_eq!(result, Err("Epoch Not Found"));
    }

    #[test]
    fn verify_proof_identifier_mismatch() {
        let mut contract = Reclaim::init();
        let witnesses = vec![Witness {
            address: "244897572368eadf65bfbc5aec98d8e5443a9072".to_string(),
            host: "test1.testnet".to_string(),
        }];
        contract.add_epoch(1, 10000, 20000, witnesses);

        let claim_info = ClaimInfo {
            provider: "http".to_string(),
            parameters: "{}".to_string(),
            context: "{}".to_string(),
        };

        let complete_claim_data = CompleteClaimData {
            identifier: "wrong_identifier".to_string(), // Doesn't match hash of claimInfo
            owner: "owner".to_string(),
            epoch: 1,
            timestampS: 1710157447,
        };

        let signed_claim = SignedClaim {
            claim: complete_claim_data,
            signatures: vec!["00".repeat(65)],
        };

        let proof = Proof {
            claimInfo: claim_info,
            signedClaim: signed_claim,
        };

        let result = contract.verify_proof(proof);
        assert_eq!(result, Err("Identifier Mismatch"));
    }

    #[test]
    fn verify_proof_invalid_signature() {
        let mut contract = Reclaim::init();
        // Different witness address than the actual signer
        let witnesses = vec![Witness {
            address: "0000000000000000000000000000000000000000".to_string(),
            host: "test1.testnet".to_string(),
        }];
        contract.add_epoch(1, 10000, 20000, witnesses);

        let claim_info = ClaimInfo {
            provider: "http".to_string(),
            parameters:"{\"body\":\"\",\"geoLocation\":\"in\",\"method\":\"GET\",\"responseMatches\":[{\"type\":\"contains\",\"value\":\"_steamid\\\">Steam ID: 76561199632643233</div>\"}],\"responseRedactions\":[{\"jsonPath\":\"\",\"regex\":\"_steamid\\\">Steam ID: (.*)</div>\",\"xPath\":\"id(\\\"responsive_page_template_content\\\")/div[@class=\\\"page_header_ctn\\\"]/div[@class=\\\"page_content\\\"]/div[@class=\\\"youraccount_steamid\\\"]\"}],\"url\":\"https://store.steampowered.com/account/\"}".to_string(),
            context: "{\"contextAddress\":\"user's address\",\"contextMessage\":\"for acmecorp.com on 1st january\"}".to_string()
        };

        let complete_claim_data = CompleteClaimData {
            identifier: "531322a6c34e5a71296a5ee07af13f0c27b5b1e50616f816374aff6064daaf55"
                .to_string(),
            owner: "e4c20c9f558160ec08106de300326f7e9c73fb7f".to_string(),
            epoch: 1,
            timestampS: 1710157447,
        };

        let sig = "52e2a591f51351c1883559f8b6c6264b9cb5984d0b7ccc805078571242166b357994460a1bf8f9903c4130f67d358d7d6e9a52df9a38c51db6a10574b946884c1b".to_string();

        let signed_claim = SignedClaim {
            claim: complete_claim_data,
            signatures: vec![sig],
        };

        let proof = Proof {
            claimInfo: claim_info,
            signedClaim: signed_claim,
        };

        let result = contract.verify_proof(proof);
        assert_eq!(result, Err("Invalid Signature"));
    }

    #[test]
    fn recover_signers_short_signature() {
        let signed_claim = SignedClaim {
            claim: CompleteClaimData {
                identifier: "test".to_string(),
                owner: "owner".to_string(),
                epoch: 1,
                timestampS: 1234567890,
            },
            signatures: vec!["a".to_string()], // Too short
        };

        let result = signed_claim.recover_signers_of_signed_claim();
        assert_eq!(result, Err("Signature too short"));
    }

    #[test]
    fn recover_signers_invalid_hex() {
        let signed_claim = SignedClaim {
            claim: CompleteClaimData {
                identifier: "test".to_string(),
                owner: "owner".to_string(),
                epoch: 1,
                timestampS: 1234567890,
            },
            signatures: vec!["zz".to_string()], // Invalid hex
        };

        let result = signed_claim.recover_signers_of_signed_claim();
        assert_eq!(result, Err("Invalid recovery parameter hex"));
    }

    #[test]
    fn recover_signers_invalid_recovery_id() {
        // Recovery byte 0xff (255) - 27 = 228, which is > 3
        let mut sig = "00".repeat(64);
        sig.push_str("ff"); // Recovery ID 255

        let signed_claim = SignedClaim {
            claim: CompleteClaimData {
                identifier: "test".to_string(),
                owner: "owner".to_string(),
                epoch: 1,
                timestampS: 1234567890,
            },
            signatures: vec![sig],
        };

        let result = signed_claim.recover_signers_of_signed_claim();
        assert_eq!(result, Err("Invalid recovery ID"));
    }

    #[test]
    fn get_addresses_formats_correctly() {
        let witnesses = vec![
            Witness {
                address: "abc123".to_string(),
                host: "host1".to_string(),
            },
            Witness {
                address: "def456".to_string(),
                host: "host2".to_string(),
            },
        ];

        let addresses = Witness::get_addresses(&witnesses);
        assert_eq!(addresses, vec!["0xabc123", "0xdef456"]);
    }

    #[test]
    fn claim_info_hash_is_deterministic() {
        let claim1 = ClaimInfo {
            provider: "http".to_string(),
            parameters: "params".to_string(),
            context: "ctx".to_string(),
        };
        let claim2 = ClaimInfo {
            provider: "http".to_string(),
            parameters: "params".to_string(),
            context: "ctx".to_string(),
        };

        assert_eq!(claim1.hash(), claim2.hash());
    }

    #[test]
    fn complete_claim_data_serialise_format() {
        let claim = CompleteClaimData {
            identifier: "abc123".to_string(),
            owner: "owner456".to_string(),
            epoch: 1,
            timestampS: 1234567890,
        };

        let serialised = claim.serialise();
        assert_eq!(serialised, "0xabc123\n0xowner456\n1234567890\n1");
    }
}
