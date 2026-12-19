//! HTTP GET for the tasks that fetch their data: ureq with rustls, trusting the operating
//! system's root certificates, as the pywhat crate's `--verify` does.

use crate::Failure;

/// The body of `url` as text; an error unless the server answers 200.
pub(crate) fn get(url: &str) -> Result<String, Failure> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        // Wikipedia refuses requests without a user agent of their own
        // (https://w.wiki/4wJS)
        .user_agent("pywhat-xtask (https://github.com/bee-san/pyWhat)")
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build()
        .into();
    let mut response = agent
        .get(url)
        .call()
        .map_err(|error| Failure::new(format!("GET {url}: {error}")))?;
    response
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
        .map_err(|error| Failure::new(format!("GET {url}: {error}")))
}
