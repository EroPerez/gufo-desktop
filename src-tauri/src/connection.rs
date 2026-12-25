//! Where the gufo server is.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Profile {
    /// `gufo serve` on this machine.
    Local { port: u16 },
    /// `gufo serve` on another machine, reached through an SSH tunnel.
    Ssh {
        destination: String,
        ssh_port: Option<u16>,
        remote_port: u16,
    },
    /// A server the network already exposes (VPN or reverse proxy).
    Url { base_url: String },
}

/// Accepts `http(s)://host[:port][/path]` and drops a trailing `/` or `/v1`.
pub fn base_url(input: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(input.trim()).map_err(|e| format!("URL no válida: {e}"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("La URL debe empezar por http:// o https://".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("La URL no puede llevar usuario ni contraseña".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("La URL no puede llevar parámetros".into());
    }
    let trimmed = url.as_str().trim_end_matches('/');
    let trimmed = trimmed.strip_suffix("/v1").unwrap_or(trimmed);
    Ok(trimmed.to_string())
}

/// Whether requests to this URL stay on this machine, so no proxy applies.
pub fn is_loopback(base_url: &str) -> bool {
    reqwest::Url::parse(base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .is_some_and(|host| {
            let host = host.trim_start_matches('[').trim_end_matches(']');
            host == "localhost"
                || host
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_urls() {
        assert_eq!(base_url(" http://box:8080/ ").unwrap(), "http://box:8080");
        assert_eq!(base_url("http://box:8080/v1/").unwrap(), "http://box:8080");
        assert_eq!(base_url("https://box/gufo/v1").unwrap(), "https://box/gufo");
    }

    #[test]
    fn rejects_other_urls() {
        for bad in [
            "box:8080",
            "file:///etc/passwd",
            "http://a:b@box",
            "http://box?x=1",
        ] {
            assert!(base_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn knows_loopback() {
        assert!(is_loopback("http://127.0.0.1:8080"));
        assert!(is_loopback("http://[::1]:8080"));
        assert!(is_loopback("http://localhost:8080"));
        assert!(!is_loopback("http://192.168.1.5:8080"));
    }

    #[test]
    fn reads_the_frontend_shape() {
        let profile: Profile = serde_json::from_str(
            r#"{"mode":"ssh","destination":"me@box","sshPort":null,"remotePort":8080}"#,
        )
        .unwrap();
        assert!(matches!(
            profile,
            Profile::Ssh {
                remote_port: 8080,
                ssh_port: None,
                ..
            }
        ));
    }
}
