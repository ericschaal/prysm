//! The Prysm a slim worker streams to. Parsing is `http::Uri`'s; only
//! Prysm's own rules are added here.
use http::Uri;
use prysm_ports::CAPTURE_STREAM_PATH;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::str::FromStr;

/// How a [`PrysmAddress`] is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// Plain HTTP: the portal itself, on the LAN.
    Http,
    /// HTTPS: through a reverse proxy that terminates TLS.
    Https,
}

impl Scheme {
    const fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

/// Where a Prysm portal is: `http://host[:port]` or `https://host[:port]`,
/// the host an IP address (IPv6 in brackets) or a name such as
/// `prysm.local`, without a path. A name is resolved at every connection
/// attempt. Serialized as the URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PrysmAddress {
    scheme: Scheme,
    /// An IP address or a host name, without brackets.
    host: String,
    port: u16,
}

impl PrysmAddress {
    #[must_use]
    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    /// The IP address or host name, without IPv6 brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port, the scheme's default (80, 443) when the URL has none.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The address itself when the host is an IP address: nothing to resolve.
    #[must_use]
    pub fn socket_addr(&self) -> Option<SocketAddr> {
        let ip: IpAddr = self.host.parse().ok()?;
        Some(SocketAddr::new(ip, self.port))
    }

    /// The capture stream's WebSocket URL: `ws://` for `http://`, `wss://`
    /// for `https://`, at [`CAPTURE_STREAM_PATH`].
    #[must_use]
    pub fn capture_stream(&self) -> Uri {
        let scheme = match self.scheme {
            Scheme::Http => "ws",
            Scheme::Https => "wss",
        };
        format!("{scheme}://{}{CAPTURE_STREAM_PATH}", self.authority())
            .parse()
            .expect("built from a parsed address")
    }

    /// `host` or `[v6]`, with `:port` unless it is the scheme's default.
    fn authority(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == self.scheme.default_port() {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }
}

impl std::fmt::Display for PrysmAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let scheme = match self.scheme {
            Scheme::Http => "http",
            Scheme::Https => "https",
        };
        write!(f, "{scheme}://{}", self.authority())
    }
}

impl FromStr for PrysmAddress {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        const EXAMPLE: &str = "such as http://192.168.1.20:8787 or https://prysm.example.com";
        let uri: Uri = text
            .parse()
            .map_err(|_| format!("is not an address, {EXAMPLE}"))?;
        let scheme = match uri.scheme_str() {
            Some("http") => Scheme::Http,
            Some("https") => Scheme::Https,
            _ => return Err(format!("needs http:// or https://, {EXAMPLE}")),
        };
        let authority = uri
            .authority()
            .ok_or_else(|| format!("needs a host, {EXAMPLE}"))?;
        let extra = uri
            .path_and_query()
            .is_some_and(|rest| !matches!(rest.as_str(), "" | "/"));
        if extra || authority.as_str().contains('@') {
            return Err(format!("needs only the address, without a path, {EXAMPLE}"));
        }
        let bracketed = authority.host();
        let v6 = bracketed
            .strip_prefix('[')
            .and_then(|v6| v6.strip_suffix(']'));
        let host = v6.unwrap_or(bracketed);
        if host.is_empty() {
            return Err(format!("needs a host, {EXAMPLE}"));
        }
        if v6.is_some_and(|v6| v6.parse::<Ipv6Addr>().is_err()) {
            return Err(format!(
                "needs an IPv6 address in brackets, not {bracketed}, {EXAMPLE}"
            ));
        }
        // `http` drops text between `]` and `:` and reads a signed port:
        // the authority must be the host, then nothing or `:` and digits.
        let after_host = authority
            .as_str()
            .strip_prefix(bracketed)
            .expect("`http` takes the host from the start of the authority");
        let port = match after_host.strip_prefix(':') {
            None if after_host.is_empty() => scheme.default_port(),
            None => {
                return Err(format!(
                    "needs only :port after the host {bracketed}, not {after_host}, {EXAMPLE}"
                ));
            }
            Some(digits) => match digits.parse::<u16>() {
                Ok(0) => return Err(format!("needs a port other than 0, {EXAMPLE}")),
                Ok(port) if digits.bytes().all(|b| b.is_ascii_digit()) => port,
                _ => return Err(format!("needs a port from 1 to 65535, {EXAMPLE}")),
            },
        };
        if host.parse::<IpAddr>().is_ok_and(|ip| ip.is_unspecified()) {
            return Err(format!("needs Prysm's address, not {host}"));
        }
        Ok(Self {
            scheme,
            host: host.to_owned(),
            port,
        })
    }
}

impl TryFrom<String> for PrysmAddress {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.parse()
            .map_err(|reason| format!("Prysm address `{text}`: {reason}"))
    }
}

impl From<PrysmAddress> for String {
    fn from(address: PrysmAddress) -> Self {
        address.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracketed_addresses() {
        let cases: Vec<(&str, bool)> =
            serde_json::from_str(include_str!("../tests/fixtures/bracketed-addresses.json"))
                .unwrap();
        for (address, valid) in cases {
            assert_eq!(address.parse::<PrysmAddress>().is_ok(), valid, "{address}");
        }
    }

    #[test]
    fn default_ports_and_the_stream_url() {
        for (text, port, shown, stream) in [
            (
                "http://192.168.1.20:8787/",
                8787,
                "http://192.168.1.20:8787",
                "ws://192.168.1.20:8787/api/v1/capture/stream",
            ),
            (
                "http://prysm.local",
                80,
                "http://prysm.local",
                "ws://prysm.local/api/v1/capture/stream",
            ),
            (
                "https://prysm.example.com",
                443,
                "https://prysm.example.com",
                "wss://prysm.example.com/api/v1/capture/stream",
            ),
            (
                "https://[fd00::20]:8443",
                8443,
                "https://[fd00::20]:8443",
                "wss://[fd00::20]:8443/api/v1/capture/stream",
            ),
        ] {
            let address: PrysmAddress = text.parse().unwrap();
            assert_eq!(address.port(), port, "{text}");
            assert_eq!(address.to_string(), shown);
            assert_eq!(address.capture_stream().to_string(), stream);
        }
        let v6: PrysmAddress = "http://[fd00::20]:8787".parse().unwrap();
        assert_eq!(v6.host(), "fd00::20");
        assert_eq!(v6.socket_addr(), Some("[fd00::20]:8787".parse().unwrap()));
        let named: PrysmAddress = "http://prysm.local:8787".parse().unwrap();
        assert_eq!(named.socket_addr(), None);
    }

    #[test]
    fn only_an_http_or_https_address() {
        for bad in [
            "192.168.1.20:8787",
            "ws://prysm.local",
            "http://prysm.local:0",
            "http://prysm.local:abc",
            "http://192.168.1.20:87870",
            "http://prysm.local:",
            "http://[fd00::20]:",
            "http://:8787",
            "http://0.0.0.0:8787",
            "http://[::]:8787",
            "http://prysm.local/api",
            "http://prysm.local/?x",
            "http://user@prysm.local",
            "http://[fd00::20]junk:8787",
            "http://[fd00::20]junk",
            "http://prysm.local:+8787",
            "http://[prysm.local]:8787",
            "http://[:]:8787",
        ] {
            assert!(bad.parse::<PrysmAddress>().is_err(), "{bad}");
        }
    }

    #[test]
    fn names_the_unreadable_part() {
        for (bad, error) in [
            ("http://prysm.local:abc", "needs a port"),
            ("http://192.168.1.20:87870", "needs a port"),
            ("http://prysm.local:", "needs a port"),
            ("http://:8787", "needs a host"),
            ("http://[]:8787", "needs a host"),
            ("http://prysm.local:+8787", "needs a port"),
            (
                "http://[prysm.local]:8787",
                "needs an IPv6 address in brackets, not [prysm.local]",
            ),
            (
                "http://[:]:8787",
                "needs an IPv6 address in brackets, not [:]",
            ),
            (
                "http://[fd00::20]junk",
                "needs only :port after the host [fd00::20], not junk",
            ),
            (
                "http://[fd00::20]junk:8787",
                "needs only :port after the host [fd00::20], not junk:8787",
            ),
        ] {
            let reason = bad.parse::<PrysmAddress>().unwrap_err();
            assert!(reason.starts_with(error), "{bad}: {reason}");
        }
    }

    #[test]
    fn serializes_as_the_url() {
        let address: PrysmAddress = serde_json::from_str(r#""https://prysm.example.com""#).unwrap();
        assert_eq!(
            serde_json::to_string(&address).unwrap(),
            r#""https://prysm.example.com""#
        );
        let error = serde_json::from_str::<PrysmAddress>(r#""prysm.local:7380""#).unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("Prysm address `prysm.local:7380`: ")
        );
    }
}
