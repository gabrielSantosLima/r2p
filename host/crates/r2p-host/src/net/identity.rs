use std::fs;
use std::path::Path;
use std::sync::Arc;

use rcgen::CertifiedKey;
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Persistent host TLS and protocol identity.
#[derive(Clone)]
pub struct HostIdentity {
    pub host_id: String,
    pub cert_fingerprint: [u8; 32],
    /// SubjectPublicKeyInfo DER of the host identity key.
    pub public_key_der: Vec<u8>,
    pub server_config: Arc<ServerConfig>,
}

fn cert_fingerprint(cert_der: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(cert_der);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

#[allow(deprecated)] // The ring provider is used instead of aws-lc for a lighter build.
fn build_server_config(cert_der: Vec<u8>, key_der: Vec<u8>) -> Result<Arc<ServerConfig>, String> {
    let cert = CertificateDer::from(cert_der);
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_der));
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|err| format!("failed to configure TLS versions: {err}"))?
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .map_err(|err| format!("failed to build TLS server config: {err}"))?;
    Ok(Arc::new(config))
}

/// Loads the persisted host identity or creates a new self-signed identity.
pub fn load_or_create(dir: &Path) -> Result<HostIdentity, String> {
    fs::create_dir_all(dir).map_err(|err| format!("failed to create identity dir: {err}"))?;

    let id_path = dir.join("host_id");
    let cert_path = dir.join("cert.der");
    let key_path = dir.join("key.pk8");
    let public_path = dir.join("public.der");

    let all_exist =
        id_path.exists() && cert_path.exists() && key_path.exists() && public_path.exists();
    if !all_exist {
        let CertifiedKey { cert, key_pair } =
            rcgen::generate_simple_self_signed(vec!["r2p-host".to_owned(), "localhost".to_owned()])
                .map_err(|err| format!("failed to generate host certificate: {err}"))?;

        let cert_der = cert.der().as_ref().to_vec();
        let key_der = key_pair.serialize_der();
        let public_der = key_pair.public_key_der();
        let host_id = Uuid::new_v4().to_string();

        fs::write(&cert_path, &cert_der).map_err(|err| format!("failed to write cert: {err}"))?;
        fs::write(&key_path, &key_der).map_err(|err| format!("failed to write key: {err}"))?;
        fs::write(&public_path, &public_der)
            .map_err(|err| format!("failed to write public key: {err}"))?;
        fs::write(&id_path, &host_id).map_err(|err| format!("failed to write host id: {err}"))?;
    }

    let host_id = fs::read_to_string(&id_path)
        .map_err(|err| format!("failed to read host id: {err}"))?
        .trim()
        .to_owned();
    let cert_der = fs::read(&cert_path).map_err(|err| format!("failed to read cert: {err}"))?;
    let key_der = fs::read(&key_path).map_err(|err| format!("failed to read key: {err}"))?;
    let public_key_der =
        fs::read(&public_path).map_err(|err| format!("failed to read public key: {err}"))?;
    let fingerprint = cert_fingerprint(&cert_der);
    let server_config = build_server_config(cert_der.clone(), key_der)?;

    Ok(HostIdentity {
        host_id,
        cert_fingerprint: fingerprint,
        public_key_der,
        server_config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_persisted_and_reloaded() {
        let dir = tempfile::tempdir().expect("temp dir");
        let first = load_or_create(dir.path()).expect("create");
        let second = load_or_create(dir.path()).expect("reload");

        assert_eq!(first.host_id, second.host_id);
        assert_eq!(first.cert_fingerprint, second.cert_fingerprint);
        assert_eq!(first.public_key_der, second.public_key_der);
        let cert_der = std::fs::read(dir.path().join("cert.der")).expect("cert file");
        assert_eq!(first.cert_fingerprint, cert_fingerprint(&cert_der));
    }
}
