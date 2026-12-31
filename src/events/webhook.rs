// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Webhook I/O is opt-in. Each attempt has a new socket and a fixed destination.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use std::{
    fs,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    time::{SystemTime, UNIX_EPOCH},
};
use ureq::{
    Agent,
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(matches!(a, 0 | 10 | 127 | 224..=255)
                || a == 100 && (64..=127).contains(&b)
                || a == 169 && b == 254
                || a == 172 && (16..=31).contains(&b)
                || a == 192 && (b == 168 || b == 0 && matches!(c, 0 | 2) || b == 88 && c == 99)
                || a == 198 && (matches!(b, 18 | 19) || b == 51 && c == 100)
                || a == 203 && b == 0 && c == 113
                || ip.octets() == [168, 63, 129, 16])
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            // Exclude mapped, translation, transition, local and special-use ranges.
            (0x2000..=0x3fff).contains(&a)
                && a != 0x2002
                && a != 0x3fff
                && !(a == 0x2001 && (b <= 0x1ff || b == 0xdb8))
        }
    }
}
fn endpoint(g: &Grant) -> Result<Uri> {
    let url = g.destination.as_deref().context("missing destination")?;
    ensure!(
        url.len() <= 2048
            && !url.contains(['?', '#', '@', '\\'])
            && url.bytes().all(|b| b.is_ascii_graphic()),
        "require a fixed URL without credentials, query or fragment"
    );
    let uri: Uri = url
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid destination"))?;
    let host = uri.host().context("missing host")?;
    ensure!(
        !host.contains('%') && uri.port_u16() != Some(0),
        "invalid host or port"
    );
    if g.loopback {
        ensure!(
            uri.scheme_str() == Some("http") && host == "127.0.0.1" && uri.port_u16().is_some(),
            "test loopback requires http://127.0.0.1 with a port"
        );
    } else {
        ensure!(
            uri.scheme_str() == Some("https")
                && (host.contains('.') || host.starts_with('['))
                && ![".localhost", ".internal", ".local", ".home.arpa", "."]
                    .iter()
                    .any(|suffix| host.to_ascii_lowercase().ends_with(suffix)),
            "use a public HTTPS receiver"
        );
        if let Ok(ip) = host.trim_matches(['[', ']']).parse() {
            ensure!(public(ip), "restricted address")
        }
    }
    Ok(uri)
}
fn key(g: &Grant) -> Result<Vec<u8>> {
    let file = g.webhook_key.as_deref().context("missing key file")?;
    ensure!(
        file.is_absolute()
            && file.is_file()
            && !crate::fsutil::is_link(file)?
            && !crate::fsutil::has_hard_links(file)?
            && file.metadata()?.len() <= 128,
        "use a small, absolute unlinked signing key file"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            file.metadata()?.permissions().mode() & 0o077 == 0,
            "restrict webhook key to its owner"
        );
    }
    let text = fs::read_to_string(file)?;
    let data = STANDARD.decode(
        text.trim()
            .strip_prefix("whsec_")
            .context("expected a Standard Webhooks secret")?,
    )?;
    ensure!((16..=64).contains(&data.len()), "invalid key size");
    Ok(data)
}
pub(super) fn validate(g: &Grant) -> Result<()> {
    endpoint(g)?;
    key(g)?;
    Ok(())
}
fn addresses(uri: &Uri, loopback: bool) -> Result<Vec<SocketAddr>> {
    let host = uri
        .host()
        .context("missing host")?
        .trim_matches(['[', ']'])
        .to_owned();
    let port = uri.port_u16().unwrap_or(443);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let result = (host.as_str(), port)
            .to_socket_addrs()
            .map(|x| x.take(17).collect::<Vec<_>>());
        let _ = tx.send(result);
    });
    let mut addresses = rx.recv_timeout(Duration::from_secs(4))??;
    ensure!(
        (1..=16).contains(&addresses.len())
            && addresses.iter().all(|s| if loopback {
                s.ip().is_loopback()
            } else {
                public(s.ip())
            }),
        "missing or restricted address"
    );
    addresses.sort_unstable();
    addresses.dedup();
    Ok(addresses)
}
pub(super) fn pin(g: &Grant) -> Result<(String, String)> {
    Ok((
        digest(serde_json::to_vec(&addresses(&endpoint(g)?, g.loopback)?)?),
        digest(key(g)?),
    ))
}

#[derive(Debug)]
struct Pinned {
    uri: Uri,
    addresses: Vec<SocketAddr>,
}
impl Resolver for Pinned {
    fn resolve(
        &self,
        uri: &Uri,
        _: &Config,
        _: NextTimeout,
    ) -> std::result::Result<ResolvedSocketAddrs, ureq::Error> {
        if uri.authority() != self.uri.authority() || uri.scheme() != self.uri.scheme() {
            return Err(ureq::Error::HostNotFound);
        }
        let mut result = self.empty();
        for ip in &self.addresses {
            result.push(*ip)
        }
        Ok(result)
    }
}
pub(super) struct Request {
    target: Pinned,
    key: Vec<u8>,
}
pub(super) enum Reply {
    Accepted,
    Rejected,
    Uncertain,
    Retry(i64),
}
pub(super) fn prepare(db: &Connection, g: &Grant) -> Result<Request> {
    let uri = endpoint(g)?;
    let addresses = addresses(&uri, g.loopback)?;
    let key = key(g)?;
    ensure!(db.prepare("SELECT 1 FROM subscriptions WHERE client=? AND generation=? AND addresses=? AND key_digest=?")?
        .exists(params![g.id,g.generation,digest(serde_json::to_vec(&addresses)?),digest(&key)])?,
        "destination or key changed, rotate after review");
    Ok(Request {
        target: Pinned { uri, addresses },
        key,
    })
}
fn signature(key: &[u8], id: &str, timestamp: u64, text: &str) -> Result<String> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(key).map_err(|_| anyhow::anyhow!("invalid key"))?;
    mac.update(format!("{id}.{timestamp}.").as_bytes());
    mac.update(text.as_bytes());
    Ok(format!(
        "v1,{}",
        STANDARD.encode(mac.finalize().into_bytes())
    ))
}
pub(super) fn send(request: Request, id: &str, text: &str) -> Result<Reply> {
    let url = request.target.uri.clone();
    let config = Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .max_response_header_size(16384)
        .timeout_global(Some(Duration::from_secs(8)))
        .build();
    let agent = Agent::with_parts(config, DefaultConnector::default(), request.target);
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let signed = signature(&request.key, id, timestamp, text)?;
    let Ok(reply) = agent
        .post(url)
        .header("Content-Type", "application/json")
        .header("webhook-id", id)
        .header("webhook-timestamp", timestamp.to_string())
        .header("webhook-signature", signed)
        .send(text.as_bytes())
    else {
        return Ok(Reply::Uncertain);
    };
    Ok(match reply.status().as_u16() {
        200..=299 => Reply::Accepted,
        408 | 425 | 429 | 500..=599 => {
            // An unparseable or date-based rate limit requires manual reconciliation.
            let wait = reply
                .headers()
                .get("Retry-After")
                .map(|v| {
                    v.to_str()
                        .ok()
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(1801)
                })
                .unwrap_or(0);
            Reply::Retry(i64::from(wait))
        }
        _ => Reply::Rejected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_nonpublic_and_unapproved_routes() {
        for addr in [
            "10.1.1.1",
            "127.0.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "::ffff:127.0.0.1",
            "fc00::1",
            "fe80::1",
            "::1",
            "0.0.0.0",
            "192.0.2.1",
            "2001:db8::1",
        ] {
            assert!(!public(addr.parse().unwrap()), "{addr}");
        }
        for url in [
            "http://public.test",
            "https://x@public.test/path",
            "https://public.test/?token=x",
            "https://169.254.169.254/latest",
            "https://localhost",
            "https://[::1]/",
        ] {
            let mut grant = Grant::default();
            grant.destination = Some(url.to_string());
            assert!(endpoint(&grant).is_err(), "{url}");
        }
    }
}
