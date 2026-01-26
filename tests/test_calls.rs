use serde_json::json;

// Path to the pre-built WASM (built with cargo near build)
const WASM_PATH: &str = "target/near/reclaim_near_contract.wasm";

#[tokio::test]
async fn test_contract_is_operational() -> Result<(), Box<dyn std::error::Error>> {
    let sandbox = near_workspaces::sandbox().await?;
    let contract_wasm = std::fs::read(WASM_PATH)?;

    let contract = sandbox.dev_deploy(&contract_wasm).await?;

    let user_account = sandbox.dev_create_account().await?;

    // Initialize the contract - the caller becomes the owner
    let init_outcome = contract.call("init").transact().await?;
    assert!(init_outcome.is_success());

    // Non-owner should not be able to add epochs
    let failed_add_epoch_outcome = user_account
        .call(contract.id(), "add_epoch")
        .args_json(json!({
            "minimum_witness_for_claim_creation": 1,
            "epoch_start": 1000,
            "epoch_end": 2000,
            "witnesses": [{"address": "244897572368eadf65bfbc5aec98d8e5443a9072", "host": "http://localhost:3030"}]
        }))
        .transact()
        .await?;
    assert!(failed_add_epoch_outcome.is_failure());

    // Owner (contract account) can add epochs
    let add_epoch_outcome = contract
        .call("add_epoch")
        .args_json(json!({
            "minimum_witness_for_claim_creation": 1,
            "epoch_start": 1000,
            "epoch_end": 2000,
            "witnesses": [{"address": "244897572368eadf65bfbc5aec98d8e5443a9072", "host": "http://localhost:3030"}]
        }))
        .transact()
        .await?;
    assert!(add_epoch_outcome.is_success());

    // Valid proof should succeed
    let verify_proof_outcome = user_account
        .call(contract.id(), "verify_proof")
        .args_json(json!({"proof": {
            "claimInfo": {
                "provider": "http",
                "parameters": "{\"body\":\"\",\"geoLocation\":\"in\",\"method\":\"GET\",\"responseMatches\":[{\"type\":\"contains\",\"value\":\"_steamid\\\">Steam ID: 76561199632643233</div>\"}],\"responseRedactions\":[{\"jsonPath\":\"\",\"regex\":\"_steamid\\\">Steam ID: (.*)</div>\",\"xPath\":\"id(\\\"responsive_page_template_content\\\")/div[@class=\\\"page_header_ctn\\\"]/div[@class=\\\"page_content\\\"]/div[@class=\\\"youraccount_steamid\\\"]\"}],\"url\":\"https://store.steampowered.com/account/\"}",
                "context": "{\"contextAddress\":\"user's address\",\"contextMessage\":\"for acmecorp.com on 1st january\"}"
            },
            "signedClaim": {
                "claim": {
                    "identifier": "531322a6c34e5a71296a5ee07af13f0c27b5b1e50616f816374aff6064daaf55",
                    "owner": "e4c20c9f558160ec08106de300326f7e9c73fb7f",
                    "epoch": 1,
                    "timestampS": 1710157447
                },
                "signatures": ["52e2a591f51351c1883559f8b6c6264b9cb5984d0b7ccc805078571242166b357994460a1bf8f9903c4130f67d358d7d6e9a52df9a38c51db6a10574b946884c1b"]
            }
        }}))
        .max_gas()
        .transact()
        .await?;
    assert!(verify_proof_outcome.is_success());

    // Invalid signature (tampered) should fail
    let failed_verify_proof_outcome = user_account
        .call(contract.id(), "verify_proof")
        .args_json(json!({"proof": {
            "claimInfo": {
                "provider": "http",
                "parameters": "{\"body\":\"\",\"geoLocation\":\"in\",\"method\":\"GET\",\"responseMatches\":[{\"type\":\"contains\",\"value\":\"_steamid\\\">Steam ID: 76561199632643233</div>\"}],\"responseRedactions\":[{\"jsonPath\":\"\",\"regex\":\"_steamid\\\">Steam ID: (.*)</div>\",\"xPath\":\"id(\\\"responsive_page_template_content\\\")/div[@class=\\\"page_header_ctn\\\"]/div[@class=\\\"page_content\\\"]/div[@class=\\\"youraccount_steamid\\\"]\"}],\"url\":\"https://store.steampowered.com/account/\"}",
                "context": "{\"contextAddress\":\"user's address\",\"contextMessage\":\"for acmecorp.com on 1st january\"}"
            },
            "signedClaim": {
                "claim": {
                    "identifier": "531322a6c34e5a71296a5ee07af13f0c27b5b1e50616f816374aff6064daaf55",
                    "owner": "e4c20c9f558160ec08106de300326f7e9c73fb7f",
                    "epoch": 1,
                    "timestampS": 1710157447
                },
                "signatures": ["52e2a591f5135111883559f8b6c6264b9cb5984d0b7ccc805078571242166b357994460a1bf8f9903c4130f67d358d7d6e9a52df9a38c51db6a10574b946884c1b"]
            }
        }}))
        .max_gas()
        .transact()
        .await?;
    assert!(failed_verify_proof_outcome.is_failure());

    Ok(())
}

#[tokio::test]
async fn test_epoch_validation() -> Result<(), Box<dyn std::error::Error>> {
    let sandbox = near_workspaces::sandbox().await?;
    let contract_wasm = std::fs::read(WASM_PATH)?;
    let contract = sandbox.dev_deploy(&contract_wasm).await?;

    let _ = contract.call("init").transact().await?;

    // epoch_start must be less than epoch_end
    let invalid_epoch_outcome = contract
        .call("add_epoch")
        .args_json(json!({
            "minimum_witness_for_claim_creation": 1,
            "epoch_start": 2000,
            "epoch_end": 1000,
            "witnesses": [{"address": "abc123", "host": "host"}]
        }))
        .transact()
        .await?;
    assert!(invalid_epoch_outcome.is_failure());

    // minimum_witness_for_claim_creation must be positive
    let zero_witness_outcome = contract
        .call("add_epoch")
        .args_json(json!({
            "minimum_witness_for_claim_creation": 0,
            "epoch_start": 1000,
            "epoch_end": 2000,
            "witnesses": [{"address": "abc123", "host": "host"}]
        }))
        .transact()
        .await?;
    assert!(zero_witness_outcome.is_failure());

    Ok(())
}

#[tokio::test]
async fn test_get_epoch_by_id() -> Result<(), Box<dyn std::error::Error>> {
    let sandbox = near_workspaces::sandbox().await?;
    let contract_wasm = std::fs::read(WASM_PATH)?;
    let contract = sandbox.dev_deploy(&contract_wasm).await?;

    let _ = contract.call("init").transact().await?;

    // Non-existent epoch should return None
    let result: Option<serde_json::Value> = contract
        .view("get_epoch_by_id")
        .args_json(json!({"epoch_id": "999"}))
        .await?
        .json()?;
    assert!(result.is_none());

    // Add an epoch
    let _ = contract
        .call("add_epoch")
        .args_json(json!({
            "minimum_witness_for_claim_creation": 2,
            "epoch_start": 1000,
            "epoch_end": 2000,
            "witnesses": [
                {"address": "witness1", "host": "host1"},
                {"address": "witness2", "host": "host2"}
            ]
        }))
        .transact()
        .await?;

    // Now epoch 1 should exist
    let result: Option<serde_json::Value> = contract
        .view("get_epoch_by_id")
        .args_json(json!({"epoch_id": "1"}))
        .await?
        .json()?;
    assert!(result.is_some());

    let epoch = result.unwrap();
    assert_eq!(epoch["id"], 1);
    assert_eq!(epoch["minimum_witness_for_claim_creation"], 2);
    assert_eq!(epoch["witnesses"].as_array().unwrap().len(), 2);

    Ok(())
}

#[tokio::test]
async fn test_verify_proof_epoch_not_found() -> Result<(), Box<dyn std::error::Error>> {
    let sandbox = near_workspaces::sandbox().await?;
    let contract_wasm = std::fs::read(WASM_PATH)?;
    let contract = sandbox.dev_deploy(&contract_wasm).await?;

    let _ = contract.call("init").transact().await?;

    // Try to verify proof for non-existent epoch
    let outcome = contract
        .call("verify_proof")
        .args_json(json!({"proof": {
            "claimInfo": {
                "provider": "http",
                "parameters": "{}",
                "context": "{}"
            },
            "signedClaim": {
                "claim": {
                    "identifier": "abc123",
                    "owner": "owner",
                    "epoch": 999,
                    "timestampS": 1234567890
                },
                "signatures": ["0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000001b"]
            }
        }}))
        .max_gas()
        .transact()
        .await?;

    assert!(outcome.is_failure());
    Ok(())
}
