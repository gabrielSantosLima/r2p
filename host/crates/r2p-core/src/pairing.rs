use hmac::{Hmac, Mac};
use sha2::Sha256;

/// PBKDF2 work factor for the pairing PIN key.
pub const PAIRING_PBKDF2_ROUNDS: u32 = 100_000;
/// How long a pending pairing request stays valid.
pub const PAIRING_TTL_SECONDS: u64 = 120;

const LABEL_CLIENT_PROOF: &[u8] = b"r2p-pair-client-v1";
const LABEL_HOST_PROOF: &[u8] = b"r2p-pair-host-v1";
const LABEL_AUTH: &[u8] = b"r2p-auth-v1";

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofRole {
    Client,
    Host,
}

/// Values bound into both pairing proofs.
#[derive(Debug, Clone, Copy)]
pub struct PairingTranscript<'a> {
    pub client_nonce: &'a [u8],
    pub host_nonce: &'a [u8],
    pub client_public_key: &'a [u8],
    pub host_cert_fingerprint: &'a [u8],
    pub device_id: &'a str,
}

/// Generates a random six-digit PIN (100000–999999).
pub fn generate_pin() -> String {
    use rand::Rng;

    rand::rng().random_range(100_000u32..=999_999).to_string()
}

/// Builds the PBKDF2 salt for a pairing attempt.
pub fn pairing_salt(pairing_id: &str, client_nonce: &[u8], host_nonce: &[u8]) -> Vec<u8> {
    let mut salt = Vec::with_capacity(pairing_id.len() + client_nonce.len() + host_nonce.len());
    salt.extend_from_slice(pairing_id.as_bytes());
    salt.extend_from_slice(client_nonce);
    salt.extend_from_slice(host_nonce);
    salt
}

/// Derives the symmetric key bound to a six-digit PIN and pairing transcript.
pub fn pairing_key(
    pin: &str,
    pairing_id: &str,
    client_nonce: &[u8],
    host_nonce: &[u8],
) -> [u8; 32] {
    let salt = pairing_salt(pairing_id, client_nonce, host_nonce);
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(pin.as_bytes(), &salt, PAIRING_PBKDF2_ROUNDS, &mut key);
    key
}

/// Computes the client or host proof for a pairing attempt.
pub fn pairing_proof(
    key: &[u8; 32],
    role: ProofRole,
    transcript: &PairingTranscript<'_>,
) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key size");
    mac.update(match role {
        ProofRole::Client => LABEL_CLIENT_PROOF,
        ProofRole::Host => LABEL_HOST_PROOF,
    });
    mac.update(transcript.client_nonce);
    mac.update(transcript.host_nonce);
    mac.update(transcript.client_public_key);
    mac.update(transcript.host_cert_fingerprint);
    mac.update(transcript.device_id.as_bytes());

    let bytes = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    out
}

/// Compares two proofs without short-circuiting on the first differing byte.
pub fn verify_proof(expected: &[u8; 32], actual: &[u8]) -> bool {
    if actual.len() != expected.len() {
        return false;
    }
    let mut diff = 0u8;
    for (left, right) in expected.iter().zip(actual.iter()) {
        diff |= left ^ right;
    }
    diff == 0
}

/// Transcript signed by a trusted client during session authentication.
pub fn auth_transcript(
    host_id: &str,
    device_id: &str,
    host_nonce: &[u8],
    client_nonce: &[u8],
    auth_nonce: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(
        LABEL_AUTH.len()
            + host_id.len()
            + device_id.len()
            + host_nonce.len()
            + client_nonce.len()
            + auth_nonce.len(),
    );
    out.extend_from_slice(LABEL_AUTH);
    out.extend_from_slice(host_id.as_bytes());
    out.extend_from_slice(device_id.as_bytes());
    out.extend_from_slice(host_nonce);
    out.extend_from_slice(client_nonce);
    out.extend_from_slice(auth_nonce);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_is_six_digits() {
        for _ in 0..100 {
            let pin = generate_pin();
            assert_eq!(pin.len(), 6);
            assert!(pin.chars().all(|ch| ch.is_ascii_digit()));
        }
    }

    #[test]
    fn pairing_proofs_are_domain_separated_and_stable() {
        let key = pairing_key("482913", "pair-1", b"client-nonce", b"host-nonce");
        let transcript = PairingTranscript {
            client_nonce: b"client-nonce",
            host_nonce: b"host-nonce",
            client_public_key: b"client-public-key",
            host_cert_fingerprint: b"host-cert-fingerprint",
            device_id: "device-1",
        };

        let client = pairing_proof(&key, ProofRole::Client, &transcript);
        let host = pairing_proof(&key, ProofRole::Host, &transcript);

        assert_ne!(client, host);
        assert!(verify_proof(&client, &client));
        assert!(!verify_proof(&client, &host));
        assert!(!verify_proof(&client, &client[..31]));
        assert_eq!(client, pairing_proof(&key, ProofRole::Client, &transcript));
    }

    #[test]
    fn wrong_pin_produces_different_proof() {
        let transcript = PairingTranscript {
            client_nonce: b"c",
            host_nonce: b"h",
            client_public_key: b"k",
            host_cert_fingerprint: b"f",
            device_id: "d",
        };
        let good = pairing_key("482913", "pair-1", b"c", b"h");
        let bad = pairing_key("482914", "pair-1", b"c", b"h");

        assert_ne!(
            pairing_proof(&good, ProofRole::Client, &transcript),
            pairing_proof(&bad, ProofRole::Client, &transcript)
        );
    }

    #[test]
    fn auth_transcript_is_deterministic() {
        let first = auth_transcript("host", "device", b"hn", b"cn", b"an");
        let second = auth_transcript("host", "device", b"hn", b"cn", b"an");
        assert_eq!(first, second);
        assert_ne!(first, auth_transcript("host", "other", b"hn", b"cn", b"an"));
    }

    fn from_hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&text[index..index + 2], 16).expect("hex byte"))
            .collect()
    }

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn proofs_match_shared_android_vector() {
        use sha2::{Digest, Sha256};

        let client_nonce =
            from_hex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        let host_nonce =
            from_hex("202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f");
        let auth_nonce =
            from_hex("404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f");
        let fingerprint =
            from_hex("a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf");
        let public_key = b"r2p-client-public-key";

        let key = pairing_key("482913", "pair-1", &client_nonce, &host_nonce);
        assert_eq!(
            to_hex(&key),
            "441517ec509902e44a763bef64bf47cd2276b1260be5c7ce34365f5f4adf2482"
        );

        let transcript = PairingTranscript {
            client_nonce: &client_nonce,
            host_nonce: &host_nonce,
            client_public_key: public_key,
            host_cert_fingerprint: &fingerprint,
            device_id: "device-1",
        };
        assert_eq!(
            to_hex(&pairing_proof(&key, ProofRole::Client, &transcript)),
            "08daeb6fe11cfd7c4cf295ef84dd4d5c53b59ca9fe8e4b68c4161c6fcbc8fa14"
        );
        assert_eq!(
            to_hex(&pairing_proof(&key, ProofRole::Host, &transcript)),
            "91563b1d7ca66d2c7b79590068df070288d8a8a6578acb5af361f2193d644739"
        );

        let auth = auth_transcript(
            "host-1",
            "device-1",
            &host_nonce,
            &client_nonce,
            &auth_nonce,
        );
        assert_eq!(
            to_hex(&Sha256::digest(&auth)),
            "362835cecd8eaa22c1a9c52000640242949967e94d95e19497e3ca89c18dab1c"
        );
    }
}
