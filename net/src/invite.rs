//! A ticket is an address and a bearer credential for a single seat. No host
//! secret key, address lookup service or permanent user identity is involved.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as BASE64};
use iroh::{EndpointAddr, EndpointId, RelayUrl, SecretKey, defaults::prod};
use std::net::{Ipv4Addr, SocketAddr};

pub type Token = [u8; 16];

pub fn random_token() -> Token {
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&SecretKey::generate().to_bytes()[..16]);
    bytes
}

fn region(relay: &RelayUrl) -> &str {
    relay
        .host_str()
        .unwrap_or_default()
        .split('.')
        .next()
        .unwrap_or_default()
}

pub struct Invite {
    pub addr: EndpointAddr,
    pub token: Token,
}

impl Invite {
    pub fn encode(&self, lan: bool) -> Result<String> {
        let mut data = self.addr.id.as_bytes().to_vec();
        data.extend(self.token);
        let mode = if lan {
            // Prefer private IPv4 addresses. Loopback is useful on a laptop
            // with no active network (two copies on the same machine).
            let sockets = self.addr.ip_addrs().filter_map(|s| match s {
                SocketAddr::V4(a) if a.ip().is_private() || a.ip().is_loopback() => Some(a),
                _ => None,
            });
            for socket in sockets.take(4) {
                data.extend(socket.ip().octets());
                data.extend(socket.port().to_be_bytes());
            }
            ensure!(data.len() > 48, "No LAN address");
            "lan"
        } else {
            region(self.addr.relay_urls().next().context("No relay")?)
        };
        Ok(format!("SS3.{mode}.{}", BASE64.encode(data)))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut parts = text.trim().splitn(3, '.');
        ensure!(parts.next() == Some("SS3"), "Wrong version");
        let mode = parts.next().context("Missing route")?;
        let encoded = parts.next().context("Missing ticket")?;
        ensure!((64..=96).contains(&encoded.len()), "Wrong size");
        let data = BASE64.decode(encoded)?;
        ensure!(data.len() >= 48, "Truncated ticket");
        let mut addr = EndpointAddr::new(EndpointId::from_bytes(data[..32].try_into()?)?);
        let token = data[32..48].try_into()?;
        if mode == "lan" {
            ensure!(
                data.len() > 48 && data.len().is_multiple_of(6),
                "Invalid LAN ticket"
            );
            for chunk in data[48..].as_chunks::<6>().0 {
                let ip = Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]);
                let port = u16::from_be_bytes([chunk[4], chunk[5]]);
                ensure!(
                    port > 0 && (ip.is_private() || ip.is_loopback()),
                    "Invalid LAN address"
                );
                addr = addr.with_ip_addr((ip, port).into());
            }
        } else {
            ensure!(data.len() == 48, "Unexpected IP addresses");
            let url = prod::default_relay_map()
                .urls::<Vec<_>>()
                .into_iter()
                .find(|url| region(url) == mode)
                .context("Unknown relay")?;
            addr = addr.with_relay_url(url);
        }
        Ok(Self { addr, token })
    }
}

#[test]
fn internet_ticket_has_no_ip_addresses_and_rejects_unknown_routes() {
    let addr = EndpointAddr::new(SecretKey::generate().public())
        .with_relay_url(prod::default_ap_relay().url)
        .with_ip_addr(([192, 168, 0, 1], 9000).into());
    let invite = Invite {
        addr,
        token: random_token(),
    };
    let code = invite.encode(false).unwrap();
    assert!(code.starts_with("SS3."));
    let decoded = Invite::parse(&code).unwrap();
    assert_eq!(decoded.token, invite.token);
    assert_eq!(decoded.addr.id, invite.addr.id);
    assert_eq!(decoded.addr.ip_addrs().count(), 0);
    assert!(Invite::parse(&code.replace("aps1-1", "xyz")).is_err());
    assert!(Invite::parse(&code.replace("SS3", "BI1")).is_err());
    assert!(Invite::parse(&code[..code.len() - 1]).is_err());
    assert!(Invite::parse(&"a".repeat(9000)).is_err());
}
