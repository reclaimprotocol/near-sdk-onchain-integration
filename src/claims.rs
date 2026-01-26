#![allow(non_snake_case)]

use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
use near_sdk::{env, near};

#[near(serializers = [json, borsh])]
#[derive(Clone, Debug)]
pub struct ClaimInfo {
    pub provider: String,
    pub parameters: String,
    pub context: String,
}

impl ClaimInfo {
    pub fn hash(&self) -> String {
        let hash_str = format!(
            "{}\n{}\n{}",
            &self.provider, &self.parameters, &self.context
        );

        hex::encode(env::keccak256(hash_str.as_bytes()).as_slice())
    }
}

#[near(serializers = [json, borsh])]
#[derive(Clone, Debug)]
pub struct CompleteClaimData {
    pub identifier: String,
    pub owner: String,
    pub epoch: u64,
    pub timestampS: u64,
}

impl CompleteClaimData {
    pub fn serialise(&self) -> String {
        format!(
            "0x{}\n0x{}\n{}\n{}",
            &self.identifier,
            &self.owner,
            &self.timestampS,
            &self.epoch
        )
    }
}

#[near(serializers = [json, borsh])]
#[derive(Clone, Debug)]
pub struct SignedClaim {
    pub claim: CompleteClaimData,
    pub signatures: Vec<String>,
}

impl SignedClaim {
    /// Recovers the Ethereum addresses of signers from the signed claim.
    ///
    /// Returns an error if any signature is malformed or recovery fails.
    pub fn recover_signers_of_signed_claim(&self) -> Result<Vec<String>, &'static str> {
        let mut expected = vec![];
        let serialised_claim = self.claim.serialise();
        let message_hash = keccak256_eth(&serialised_claim);

        for complete_signature in &self.signatures {
            // Signature must be at least 2 characters for the recovery parameter
            if complete_signature.len() < 2 {
                return Err("Signature too short");
            }

            // Extract recovery parameter (last byte as hex = last 2 chars)
            let rec_param = &complete_signature[complete_signature.len() - 2..];
            let sig_hex = &complete_signature[..complete_signature.len() - 2];

            let rec_dec = hex::decode(rec_param).map_err(|_| "Invalid recovery parameter hex")?;
            let rec_byte = *rec_dec.first().ok_or("Empty recovery parameter")?;

            // Ethereum signatures use 27/28 (legacy) or 0/1 (modern)
            // Normalize to 0-3 range for ECDSA recovery
            let rec_norm = if rec_byte >= 27 {
                rec_byte - 27
            } else {
                rec_byte
            };

            // Recovery ID: bit 0 = y_is_odd, bit 1 = x_is_reduced
            // Valid values are 0-3; values >= 4 would be invalid but RecoveryId::new handles this
            if rec_norm > 3 {
                return Err("Invalid recovery ID");
            }
            let id = RecoveryId::new(rec_norm & 1 != 0, rec_norm & 2 != 0);

            let r_s = hex::decode(sig_hex).map_err(|_| "Invalid signature hex")?;
            let signature = Signature::from_bytes(r_s.as_slice().into())
                .map_err(|_| "Invalid signature format")?;

            // Recover the public key from the signature
            let verkey = VerifyingKey::recover_from_prehash(&message_hash, &signature, id)
                .map_err(|_| "Failed to recover public key")?;

            // Convert to Ethereum address (last 20 bytes of keccak256 of uncompressed pubkey)
            let key: Vec<u8> = verkey.to_encoded_point(false).as_bytes().into();
            let hash = env::keccak256(&key[1..]);
            let address_bytes = &hash[12..];
            let public_key = append_0x(&hex::encode(address_bytes));
            expected.push(public_key);
        }
        Ok(expected)
    }
}

#[near(serializers = [json, borsh])]
#[derive(Clone, Debug)]
pub struct Proof {
    pub claimInfo: ClaimInfo,
    pub signedClaim: SignedClaim,
}

pub fn keccak256_eth(message: &str) -> Vec<u8> {
    let message: &[u8] = message.as_ref();
    let mut eth_message = format!("\x19Ethereum Signed Message:\n{}", message.len()).into_bytes();
    eth_message.extend_from_slice(message);
    env::keccak256(&eth_message)
}

pub fn append_0x(content: &str) -> String {
    let mut initializer = String::from("0x");
    initializer.push_str(content);
    initializer
}
