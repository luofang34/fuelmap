//! End-to-end encryption (`XChaCha20-Poly1305` + `HKDF-SHA256`) matching `sokoly-cloud/doc-sync`.
//!
//! Wire format: `[version: 1B = 0x01][key_id: 8B][nonce: 24B][ciphertext + 16B tag]`.

use std::fmt;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::FuelMapError;

/// Binary E2EE envelope version byte.
pub const E2EE_VERSION: u8 = 1;
/// Length of a Sync Master Key (SMK) in bytes.
pub const SMK_LEN: usize = 32;
/// Length of the public SMK fingerprint in bytes.
pub const KEY_ID_LEN: usize = 8;
/// Length of an XChaCha20-Poly1305 random nonce in bytes.
pub const NONCE_LEN: usize = 24;
/// Length of the Poly1305 authentication tag in bytes.
pub const TAG_LEN: usize = 16;
/// Header size (`version` + `key_id` + `nonce`).
pub const HEADER_LEN: usize = 1 + KEY_ID_LEN + NONCE_LEN;

const KEY_ID_DOMAIN: &[u8] = b"sokoly-smk-id-v1:";
const HKDF_SALT: &[u8] = b"sokoly-doc-sync-v1";
const SHA256_BLOCK_LEN: usize = 64;

/// Discriminates encrypted payloads in AAD so ops and snapshots cannot be swapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EnvelopeKind {
    /// Incremental Loro operation update (`payload_b64`).
    Op = 1,
    /// Compacted Loro snapshot (`compact_snapshot_b64` / `snapshot_b64`).
    Snapshot = 2,
}

/// Zeroizing 32-byte Sync Master Key paired with its public 8-byte `key_id`.
#[derive(Clone)]
pub struct E2eeKeyMaterial {
    smk: Zeroizing<[u8; SMK_LEN]>,
    key_id: [u8; KEY_ID_LEN],
}

impl fmt::Debug for E2eeKeyMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("E2eeKeyMaterial")
            .field("key_id", &self.key_id_hex())
            .finish_non_exhaustive()
    }
}

impl E2eeKeyMaterial {
    /// Builds key material from a 32-byte SMK and computes its public `key_id`.
    #[must_use]
    pub fn from_smk(smk: [u8; SMK_LEN]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(KEY_ID_DOMAIN);
        hasher.update(smk);
        let digest = hasher.finalize();
        let mut key_id = [0_u8; KEY_ID_LEN];
        if let Some(prefix) = digest.get(..KEY_ID_LEN) {
            key_id.copy_from_slice(prefix);
        }
        Self {
            smk: Zeroizing::new(smk),
            key_id,
        }
    }

    /// Lowercase 16-character hex fingerprint of the SMK.
    #[must_use]
    pub fn key_id_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(KEY_ID_LEN * 2);
        for byte in self.key_id {
            if let (Some(&hi), Some(&lo)) = (
                HEX.get(usize::from(byte >> 4)),
                HEX.get(usize::from(byte & 0x0f)),
            ) {
                out.push(char::from(hi));
                out.push(char::from(lo));
            }
        }
        out
    }

    /// Derives a per-`(user_id, doc_id)` 32-byte subkey using RFC 5869 `HKDF-SHA256`.
    #[must_use]
    pub fn derive_doc_key(&self, user_id: &str, doc_id: &str) -> Zeroizing<[u8; SMK_LEN]> {
        let prk = hmac_sha256(HKDF_SALT, self.smk.as_slice());
        let info = format!("sokoly-doc-sync:v1:{user_id}:{doc_id}");
        let mut msg = Vec::with_capacity(info.len() + 1);
        msg.extend_from_slice(info.as_bytes());
        msg.push(1);
        Zeroizing::new(hmac_sha256(&prk, &msg))
    }

    /// Encrypts `plaintext` for `(user_id, doc_id, kind)` with a fresh random 24-byte nonce.
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Crypto`] if encryption fails.
    pub fn encrypt(
        &self,
        user_id: &str,
        doc_id: &str,
        kind: EnvelopeKind,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, FuelMapError> {
        let mut nonce = [0_u8; NONCE_LEN];
        let a = uuid::Uuid::new_v4();
        let b = uuid::Uuid::new_v4();
        if let Some(head) = nonce.get_mut(..16) {
            head.copy_from_slice(a.as_bytes());
        }
        if let (Some(tail), Some(src)) = (nonce.get_mut(16..NONCE_LEN), b.as_bytes().get(..8)) {
            tail.copy_from_slice(src);
        }
        self.encrypt_with_nonce(user_id, doc_id, kind, plaintext, nonce)
    }

    /// Encrypts `plaintext` using an explicit 24-byte nonce (used for deterministic tests).
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Crypto`] if encryption fails.
    pub fn encrypt_with_nonce(
        &self,
        user_id: &str,
        doc_id: &str,
        kind: EnvelopeKind,
        plaintext: &[u8],
        nonce: [u8; NONCE_LEN],
    ) -> Result<Vec<u8>, FuelMapError> {
        let doc_key = self.derive_doc_key(user_id, doc_id);
        let cipher = XChaCha20Poly1305::new(doc_key.as_slice().into());
        let aad = build_aad(user_id, doc_id, kind, &self.key_id);
        let ct = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| FuelMapError::Crypto("aead encryption failed".to_owned()))?;
        let mut out = Vec::with_capacity(HEADER_LEN + ct.len());
        out.push(E2EE_VERSION);
        out.extend_from_slice(&self.key_id);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    /// Verifies header/key fingerprint/AAD and decrypts an envelope produced by [`Self::encrypt`].
    ///
    /// # Errors
    ///
    /// Returns [`FuelMapError::Crypto`] on version mismatch, wrong key, or tampered ciphertext.
    pub fn decrypt(
        &self,
        user_id: &str,
        doc_id: &str,
        kind: EnvelopeKind,
        envelope: &[u8],
    ) -> Result<Vec<u8>, FuelMapError> {
        if envelope.len() < HEADER_LEN + TAG_LEN {
            return Err(FuelMapError::Crypto("envelope truncated".to_owned()));
        }
        if envelope.first().copied() != Some(E2EE_VERSION) {
            return Err(FuelMapError::Crypto(
                "unsupported envelope version".to_owned(),
            ));
        }
        let key_slice = envelope
            .get(1..1 + KEY_ID_LEN)
            .ok_or_else(|| FuelMapError::Crypto("missing key_id".to_owned()))?;
        if key_slice != self.key_id {
            return Err(FuelMapError::Crypto("SMK key_id mismatch".to_owned()));
        }
        let nonce_slice = envelope
            .get(1 + KEY_ID_LEN..HEADER_LEN)
            .ok_or_else(|| FuelMapError::Crypto("missing nonce".to_owned()))?;
        let ct = envelope
            .get(HEADER_LEN..)
            .ok_or_else(|| FuelMapError::Crypto("missing ciphertext".to_owned()))?;
        let doc_key = self.derive_doc_key(user_id, doc_id);
        let cipher = XChaCha20Poly1305::new(doc_key.as_slice().into());
        let aad = build_aad(user_id, doc_id, kind, &self.key_id);
        cipher
            .decrypt(
                XNonce::from_slice(nonce_slice),
                Payload { msg: ct, aad: &aad },
            )
            .map_err(|_| FuelMapError::Crypto("aead decryption failed".to_owned()))
    }
}

fn build_aad(
    user_id: &str,
    doc_id: &str,
    kind: EnvelopeKind,
    key_id: &[u8; KEY_ID_LEN],
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(user_id.len() + doc_id.len() + KEY_ID_LEN + 8);
    aad.push(E2EE_VERSION);
    aad.push(kind as u8);
    aad.extend_from_slice(key_id);
    aad.extend_from_slice(user_id.as_bytes());
    aad.push(b':');
    aad.extend_from_slice(doc_id.as_bytes());
    aad
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; SMK_LEN] {
    let mut key_block = Zeroizing::new([0_u8; SHA256_BLOCK_LEN]);
    if key.len() > SHA256_BLOCK_LEN {
        let hashed = Sha256::digest(key);
        if let Some(prefix) = key_block.get_mut(..hashed.len()) {
            prefix.copy_from_slice(&hashed);
        }
    } else if let Some(prefix) = key_block.get_mut(..key.len()) {
        prefix.copy_from_slice(key);
    }
    let mut ipad = Zeroizing::new([0x36_u8; SHA256_BLOCK_LEN]);
    let mut opad = Zeroizing::new([0x5c_u8; SHA256_BLOCK_LEN]);
    for ((ip, op), kb) in ipad.iter_mut().zip(opad.iter_mut()).zip(key_block.iter()) {
        *ip ^= *kb;
        *op ^= *kb;
    }
    let mut inner = Sha256::new();
    inner.update(ipad.as_slice());
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad.as_slice());
    outer.update(inner_hash);
    let digest = outer.finalize();
    let mut out = [0_u8; SMK_LEN];
    out.copy_from_slice(&digest);
    out
}
