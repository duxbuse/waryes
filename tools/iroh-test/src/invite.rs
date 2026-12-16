use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as BASE64};
use iroh::{EndpointAddr, EndpointId, RelayUrl, SecretKey, defaults::prod};

pub struct Invite {
    id: EndpointId,
    relay: RelayUrl,
    pub token: [u8; 16],
    pub relay_only: bool,
}

fn region(url: &RelayUrl) -> &str {
    url.host_str()
        .unwrap_or_default()
        .split('.')
        .next()
        .unwrap_or_default()
}

impl Invite {
    pub fn new(id: EndpointId, relay: RelayUrl, relay_only: bool) -> Self {
        // Generate an independent one-use capability. Never export the endpoint's secret key.
        let mut token = [0; 16];
        token.copy_from_slice(&SecretKey::generate().to_bytes()[..16]);
        Self {
            id,
            relay,
            token,
            relay_only,
        }
    }

    pub fn code(&self) -> String {
        let mode = if self.relay_only { "wy1r" } else { "wy1a" };
        let mut bytes = self.id.as_bytes().to_vec();
        bytes.extend(self.token);
        format!("{mode}.{}.{}", region(&self.relay), BASE64.encode(bytes))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut parts = text.trim().splitn(3, '.');
        let relay_only = match parts.next() {
            Some("wy1a") => false,
            Some("wy1r") => true,
            _ => anyhow::bail!("Unrecognised invite. Check you both have the same build."),
        };
        let name = parts.next().context("Missing relay")?;
        let relay = prod::default_relay_map()
            .urls::<Vec<_>>()
            .into_iter()
            .find(|url| region(url) == name)
            .context("Invalid relay")?;
        let encoded = parts.next().context("Incomplete invite")?;
        ensure!(encoded.len() == 64, "Copy the entire invite on one line.");
        let mut bytes = [0; 48];
        BASE64.decode_slice(encoded, &mut bytes)?;
        let id = EndpointId::from_bytes(bytes[..32].try_into()?)?;
        Ok(Self {
            id,
            relay,
            relay_only,
            token: bytes[32..].try_into()?,
        })
    }

    pub fn addr(&self) -> EndpointAddr {
        EndpointAddr::new(self.id).with_relay_url(self.relay.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_preserves_identity_and_mode_and_restricts_relay() {
        let id = iroh::SecretKey::generate().public();
        let relay = iroh::defaults::prod::default_ap_relay().url;
        let original = Invite::new(id, relay, true);
        let code = original.code();
        let decoded = Invite::parse(&code).unwrap();
        assert_eq!(original.addr(), decoded.addr());
        assert_eq!(original.token, decoded.token);
        assert!(decoded.relay_only);
        assert!(Invite::parse(&code.replace("aps1-1", "other")).is_err());
        assert!(Invite::parse(&code[..code.len() - 1]).is_err());
    }
}
