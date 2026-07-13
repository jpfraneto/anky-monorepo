//! Continuity — the deployed ERC-721 MIRROR contract on Base mainnet.
//!
//! The backend is the mintSigner: it authorizes claims (EIP-712 MirrorClaim)
//! and gifts (EIP-712 MirrorGift), and — as contract owner — finalizes a
//! token's metadata once the artifact exists (`finalizeMirror`).
//!
//! Interface facts below were verified against the deployed bytecode at
//! CONTINUITY_CONTRACT (typehash preimages matched on-chain constants):
//!   MirrorClaim(address to,uint256 fid,string initialTokenURI,bytes32 reflectionHash,uint256 deadline)
//!   MirrorGift(address sponsor,uint256 sponsorFid,uint256 giftedFid)
//!   domain = EIP712("Continuity", "1"), chainId 8453.

use secp256k1::{Message, PublicKey, Secp256k1, SecretKey};
use sha3::{Digest, Keccak256};

use crate::error::AppError;

pub const CONTINUITY_CONTRACT: &str = "0x807218979b3d740d56290cea396877d09d5e6d09";
const BASE_CHAIN_ID: u64 = 8453;

/// The mintSigner private key. Without it the signer endpoints answer 503 —
/// never a fake signature.
pub fn mint_signer_key() -> Option<String> {
    std::env::var("CONTINUITY_MINT_SIGNER_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty())
}

fn abi_u256(val: &[u8]) -> [u8; 32] {
    let mut buf = [0u8; 32];
    let start = 32usize.saturating_sub(val.len());
    buf[start..].copy_from_slice(val);
    buf
}

fn abi_address(addr: &str) -> Result<[u8; 32], AppError> {
    let raw = addr.strip_prefix("0x").unwrap_or(addr);
    let bytes =
        hex::decode(raw).map_err(|_| AppError::BadRequest(format!("invalid address: {addr}")))?;
    if bytes.len() != 20 {
        return Err(AppError::BadRequest(format!("invalid address: {addr}")));
    }
    Ok(abi_u256(&bytes))
}

fn u64_be(v: u64) -> Vec<u8> {
    let bytes = v.to_be_bytes();
    let start = bytes.iter().position(|&b| b != 0).unwrap_or(7);
    bytes[start..].to_vec()
}

fn keccak(data: &[u8]) -> [u8; 32] {
    let digest = Keccak256::digest(data);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn domain_separator() -> [u8; 32] {
    let type_hash = keccak(
        b"EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)",
    );
    let mut enc = Vec::with_capacity(5 * 32);
    enc.extend_from_slice(&type_hash);
    enc.extend_from_slice(&keccak(b"Continuity"));
    enc.extend_from_slice(&keccak(b"1"));
    enc.extend_from_slice(&abi_u256(&u64_be(BASE_CHAIN_ID)));
    enc.extend_from_slice(
        &abi_address(CONTINUITY_CONTRACT).expect("contract address constant is valid"),
    );
    keccak(&enc)
}

fn eip712_digest(struct_hash: &[u8; 32]) -> [u8; 32] {
    let mut data = Vec::with_capacity(66);
    data.push(0x19);
    data.push(0x01);
    data.extend_from_slice(&domain_separator());
    data.extend_from_slice(struct_hash);
    keccak(&data)
}

fn sign_digest(digest: &[u8; 32], private_key_hex: &str) -> Result<[u8; 65], AppError> {
    let key_bytes = hex::decode(
        private_key_hex
            .strip_prefix("0x")
            .unwrap_or(private_key_hex),
    )
    .map_err(|_| AppError::Internal("invalid CONTINUITY_MINT_SIGNER_KEY".into()))?;
    let secret_key = SecretKey::from_slice(&key_bytes)
        .map_err(|_| AppError::Internal("invalid CONTINUITY_MINT_SIGNER_KEY".into()))?;
    let message = Message::from_digest_slice(digest)
        .map_err(|_| AppError::Internal("invalid digest".into()))?;
    let secp = Secp256k1::new();
    let sig = secp.sign_ecdsa_recoverable(&message, &secret_key);
    let (recovery_id, compact) = sig.serialize_compact();
    let mut out = [0u8; 65];
    out[..64].copy_from_slice(&compact);
    out[64] = recovery_id.to_i32() as u8 + 27;
    Ok(out)
}

fn evm_address_from_public_key(public_key: &PublicKey) -> String {
    let uncompressed = public_key.serialize_uncompressed();
    let digest = Keccak256::digest(&uncompressed[1..]);
    format!("0x{}", hex::encode(&digest[12..]))
}

pub fn signer_address(private_key_hex: &str) -> Result<String, AppError> {
    let key_bytes = hex::decode(
        private_key_hex
            .strip_prefix("0x")
            .unwrap_or(private_key_hex),
    )
    .map_err(|_| AppError::Internal("invalid CONTINUITY_MINT_SIGNER_KEY".into()))?;
    let secret_key = SecretKey::from_slice(&key_bytes)
        .map_err(|_| AppError::Internal("invalid CONTINUITY_MINT_SIGNER_KEY".into()))?;
    let secp = Secp256k1::new();
    Ok(evm_address_from_public_key(&PublicKey::from_secret_key(
        &secp,
        &secret_key,
    )))
}

/// Sign a MirrorClaim. `reflection_hash` is 32 bytes (0x-hex).
pub fn sign_mirror_claim(
    private_key_hex: &str,
    to: &str,
    fid: u64,
    initial_token_uri: &str,
    reflection_hash: &str,
    deadline: u64,
) -> Result<String, AppError> {
    let type_hash = keccak(
        b"MirrorClaim(address to,uint256 fid,string initialTokenURI,bytes32 reflectionHash,uint256 deadline)",
    );
    let hash_bytes = hex::decode(
        reflection_hash
            .strip_prefix("0x")
            .unwrap_or(reflection_hash),
    )
    .map_err(|_| AppError::Internal("invalid reflection hash".into()))?;
    if hash_bytes.len() != 32 {
        return Err(AppError::Internal(
            "reflection hash must be 32 bytes".into(),
        ));
    }
    let mut enc = Vec::with_capacity(6 * 32);
    enc.extend_from_slice(&type_hash);
    enc.extend_from_slice(&abi_address(to)?);
    enc.extend_from_slice(&abi_u256(&u64_be(fid)));
    enc.extend_from_slice(&keccak(initial_token_uri.as_bytes()));
    enc.extend_from_slice(&hash_bytes);
    enc.extend_from_slice(&abi_u256(&u64_be(deadline)));
    let digest = eip712_digest(&keccak(&enc));
    let sig = sign_digest(&digest, private_key_hex)?;
    Ok(format!("0x{}", hex::encode(sig)))
}

/// Sign a MirrorGift. The deployed struct has no deadline.
pub fn sign_mirror_gift(
    private_key_hex: &str,
    sponsor: &str,
    sponsor_fid: u64,
    gifted_fid: u64,
) -> Result<String, AppError> {
    let type_hash = keccak(b"MirrorGift(address sponsor,uint256 sponsorFid,uint256 giftedFid)");
    let mut enc = Vec::with_capacity(4 * 32);
    enc.extend_from_slice(&type_hash);
    enc.extend_from_slice(&abi_address(sponsor)?);
    enc.extend_from_slice(&abi_u256(&u64_be(sponsor_fid)));
    enc.extend_from_slice(&abi_u256(&u64_be(gifted_fid)));
    let digest = eip712_digest(&keccak(&enc));
    let sig = sign_digest(&digest, private_key_hex)?;
    Ok(format!("0x{}", hex::encode(sig)))
}

/* ---------------- finalizeMirror transaction ---------------- */

async fn rpc_call(
    rpc_url: &str,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, AppError> {
    let client = reqwest::Client::new();
    let body = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let resp = client
        .post(rpc_url)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("RPC request failed: {e}")))?;
    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("RPC response parse failed: {e}")))?;
    if let Some(error) = json.get("error") {
        return Err(AppError::Internal(format!("RPC error: {error}")));
    }
    Ok(json["result"].clone())
}

fn pad32(len: usize) -> usize {
    (len + 31) / 32 * 32
}

/// Encode finalizeMirror(uint256 tokenId, string finalTokenURI, bytes32 artifactHash).
fn encode_finalize_calldata(
    token_id: u64,
    final_token_uri: &str,
    artifact_hash: &[u8; 32],
) -> Vec<u8> {
    let selector = &Keccak256::digest(b"finalizeMirror(uint256,string,bytes32)")[..4];
    let uri_bytes = final_token_uri.as_bytes();
    let mut data = Vec::new();
    data.extend_from_slice(selector);
    data.extend_from_slice(&abi_u256(&u64_be(token_id)));
    data.extend_from_slice(&abi_u256(&u64_be(3 * 32))); // offset to string
    data.extend_from_slice(artifact_hash);
    data.extend_from_slice(&abi_u256(&u64_be(uri_bytes.len() as u64)));
    data.extend_from_slice(uri_bytes);
    data.resize(data.len() + pad32(uri_bytes.len()) - uri_bytes.len(), 0);
    data
}

fn rlp_bytes(data: &[u8]) -> Vec<u8> {
    if data.len() == 1 && data[0] < 0x80 {
        return data.to_vec();
    }
    if data.is_empty() {
        return vec![0x80];
    }
    if data.len() < 56 {
        let mut out = vec![0x80 + data.len() as u8];
        out.extend_from_slice(data);
        out
    } else {
        let len = data.len();
        let be = len.to_be_bytes();
        let start = be.iter().position(|&b| b != 0).unwrap_or(be.len() - 1);
        let len_bytes = &be[start..];
        let mut out = vec![0xb7 + len_bytes.len() as u8];
        out.extend_from_slice(len_bytes);
        out.extend_from_slice(data);
        out
    }
}

fn rlp_list(items: &[Vec<u8>]) -> Vec<u8> {
    let payload: Vec<u8> = items.iter().flat_map(|i| i.iter().copied()).collect();
    if payload.len() < 56 {
        let mut out = vec![0xc0 + payload.len() as u8];
        out.extend_from_slice(&payload);
        out
    } else {
        let len = payload.len();
        let be = len.to_be_bytes();
        let start = be.iter().position(|&b| b != 0).unwrap_or(be.len() - 1);
        let len_bytes = &be[start..];
        let mut out = vec![0xf7 + len_bytes.len() as u8];
        out.extend_from_slice(len_bytes);
        out.extend_from_slice(&payload);
        out
    }
}

fn trim_zeros(data: &[u8]) -> &[u8] {
    let start = data.iter().position(|&b| b != 0).unwrap_or(data.len());
    &data[start..]
}

/// Send finalizeMirror from the owner/mintSigner wallet. Returns the tx hash.
pub async fn send_finalize_mirror(
    rpc_url: &str,
    private_key_hex: &str,
    token_id: u64,
    final_token_uri: &str,
    artifact_hash: &[u8; 32],
) -> Result<String, AppError> {
    let key_bytes = hex::decode(
        private_key_hex
            .strip_prefix("0x")
            .unwrap_or(private_key_hex),
    )
    .map_err(|_| AppError::Internal("invalid CONTINUITY_MINT_SIGNER_KEY".into()))?;
    let secret_key = SecretKey::from_slice(&key_bytes)
        .map_err(|_| AppError::Internal("invalid CONTINUITY_MINT_SIGNER_KEY".into()))?;
    let secp = Secp256k1::new();
    let from_address = evm_address_from_public_key(&PublicKey::from_secret_key(&secp, &secret_key));

    let calldata = encode_finalize_calldata(token_id, final_token_uri, artifact_hash);
    let calldata_hex = format!("0x{}", hex::encode(&calldata));

    let nonce_res = rpc_call(
        rpc_url,
        "eth_getTransactionCount",
        serde_json::json!([from_address, "latest"]),
    )
    .await?;
    let nonce = u64::from_str_radix(
        nonce_res
            .as_str()
            .unwrap_or("0x0")
            .strip_prefix("0x")
            .unwrap_or("0"),
        16,
    )
    .map_err(|_| AppError::Internal("failed to parse tx count".into()))?;

    let gas_price_res = rpc_call(rpc_url, "eth_gasPrice", serde_json::json!([])).await?;
    let gas_price = u64::from_str_radix(
        gas_price_res
            .as_str()
            .unwrap_or("0x0")
            .strip_prefix("0x")
            .unwrap_or("0"),
        16,
    )
    .unwrap_or(1_000_000_000);
    let max_priority_fee: u64 = 100_000;
    let max_fee_per_gas = gas_price
        .saturating_mul(2)
        .max(max_priority_fee + gas_price);

    let gas_limit = match rpc_call(
        rpc_url,
        "eth_estimateGas",
        serde_json::json!([{ "from": from_address, "to": CONTINUITY_CONTRACT, "data": calldata_hex }]),
    )
    .await
    {
        Ok(v) => u64::from_str_radix(
            v.as_str().unwrap_or("0x0").strip_prefix("0x").unwrap_or("0"),
            16,
        )
        .map(|g| g.saturating_mul(13) / 10)
        .unwrap_or(300_000),
        Err(e) => {
            // an estimate revert means the call itself would revert — surface it
            return Err(AppError::Internal(format!(
                "finalizeMirror would revert: {e}"
            )));
        }
    };

    let to_bytes = hex::decode(CONTINUITY_CONTRACT.strip_prefix("0x").unwrap()).unwrap();
    let items = vec![
        rlp_bytes(trim_zeros(&u64_be(BASE_CHAIN_ID))),
        rlp_bytes(trim_zeros(&u64_be(nonce))),
        rlp_bytes(trim_zeros(&u64_be(max_priority_fee))),
        rlp_bytes(trim_zeros(&u64_be(max_fee_per_gas))),
        rlp_bytes(trim_zeros(&u64_be(gas_limit))),
        rlp_bytes(&to_bytes),
        rlp_bytes(&[]), // value = 0
        rlp_bytes(&calldata),
        rlp_list(&[]), // access list
    ];
    let unsigned_rlp = rlp_list(&items);
    let mut to_hash = vec![0x02];
    to_hash.extend_from_slice(&unsigned_rlp);
    let tx_digest = Keccak256::digest(&to_hash);

    let msg = Message::from_digest_slice(&tx_digest)
        .map_err(|_| AppError::Internal("invalid tx digest".into()))?;
    let sig = secp.sign_ecdsa_recoverable(&msg, &secret_key);
    let (recovery_id, compact) = sig.serialize_compact();
    let v = recovery_id.to_i32() as u8;
    let v_bytes = [v];

    let mut signed_items = items;
    signed_items.push(rlp_bytes(if v == 0 { &[] } else { &v_bytes }));
    signed_items.push(rlp_bytes(trim_zeros(&compact[..32])));
    signed_items.push(rlp_bytes(trim_zeros(&compact[32..])));
    let signed_rlp = rlp_list(&signed_items);
    let mut raw_tx = vec![0x02];
    raw_tx.extend_from_slice(&signed_rlp);

    let result = rpc_call(
        rpc_url,
        "eth_sendRawTransaction",
        serde_json::json!([format!("0x{}", hex::encode(&raw_tx))]),
    )
    .await?;
    result
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| AppError::Internal("eth_sendRawTransaction returned non-string".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typehashes_match_deployed_contract() {
        // constants read from the deployed contract at CONTINUITY_CONTRACT
        assert_eq!(
            format!("0x{}", hex::encode(keccak(
                b"MirrorClaim(address to,uint256 fid,string initialTokenURI,bytes32 reflectionHash,uint256 deadline)"
            ))),
            "0x70d2413a79a1f99b2c15f86b6ed316e317d3ac6b0885c8c6ff15b561c7ee968a"
        );
        assert_eq!(
            format!(
                "0x{}",
                hex::encode(keccak(
                    b"MirrorGift(address sponsor,uint256 sponsorFid,uint256 giftedFid)"
                ))
            ),
            "0x24ebe5b4b7fe575d94e23c35aa7d9702f4eeb8666f8b5d1a4704d2bb4f0f3f42"
        );
    }

    #[test]
    fn finalize_calldata_selector() {
        let data = encode_finalize_calldata(1, "https://x/1.json", &[0u8; 32]);
        assert_eq!(hex::encode(&data[..4]), "eba6aec3"); // verified against deployed dispatch table
    }
}
