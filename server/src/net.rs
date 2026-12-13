//! Which addresses count as "at home", and which proxies are believed (`src/net.mjs`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// A range of addresses (`BlockList.addSubnet`).
#[derive(Clone, Copy, Debug)]
pub struct Net(IpAddr, u8);

impl Net {
    fn contains(&self, a: &IpAddr) -> bool {
        match (self.0, a) {
            (IpAddr::V4(n), IpAddr::V4(x)) => prefix_eq(&n.octets(), &x.octets(), self.1),
            (IpAddr::V6(n), IpAddr::V6(x)) => prefix_eq(&n.octets(), &x.octets(), self.1),
            _ => false,
        }
    }
}

fn prefix_eq(a: &[u8], b: &[u8], bits: u8) -> bool {
    let full = usize::from(bits / 8);
    let rest = bits % 8;
    if a.get(..full) != b.get(..full) {
        return false;
    }
    if rest == 0 {
        return true;
    }
    let mask = 0xffu8 << (8 - rest);
    matches!((a.get(full), b.get(full)), (Some(x), Some(y)) if x & mask == y & mask)
}

const HOME: [(IpAddr, u8); 9] = [
    (IpAddr::V4(Ipv4Addr::new(127, 0, 0, 0)), 8),
    (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 0)), 8),
    (IpAddr::V4(Ipv4Addr::new(172, 16, 0, 0)), 12),
    (IpAddr::V4(Ipv4Addr::new(192, 168, 0, 0)), 16),
    (IpAddr::V4(Ipv4Addr::new(169, 254, 0, 0)), 16),
    (IpAddr::V4(Ipv4Addr::new(100, 64, 0, 0)), 10),
    (IpAddr::V6(Ipv6Addr::LOCALHOST), 128),
    (IpAddr::V6(Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0)), 7),
    (IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0)), 10),
];

/// "Plain" form of an address as a socket or header gives it: no quotes, brackets, port, zone or `::ffff:`.
pub fn plain_address(addr: &str) -> String {
    let mut a = addr
        .trim()
        .trim_start_matches('"')
        .trim_end_matches('"')
        .to_string();
    if let Some(inner) = a.strip_prefix('[').and_then(|r| r.split_once(']')) {
        let (host, after) = inner;
        if after.is_empty()
            || (after.starts_with(':')
                && after.len() > 1
                && after[1..].chars().all(|c| c.is_ascii_digit()))
        {
            a = host.to_string();
        }
    } else if let Some((host, port)) = a.rsplit_once(':') {
        if host.split('.').count() == 4
            && host
                .split('.')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
            && !port.is_empty()
            && port.chars().all(|c| c.is_ascii_digit())
        {
            a = host.to_string();
        }
    }
    if let Some(i) = a.find('%') {
        a.truncate(i);
    }
    let lower = a.to_ascii_lowercase();
    if let Some(v4) = lower.strip_prefix("::ffff:") {
        if v4.parse::<Ipv4Addr>().is_ok() {
            return v4.to_string();
        }
    }
    a
}

/// `isIP`: the address, if it's a plain IPv4 or IPv6 one.
pub fn ip_of(a: &str) -> Option<IpAddr> {
    a.parse::<IpAddr>().ok()
}

/// Is this a home (or Tailscale) address? Anything that isn't a plain address counts as not (`isHomeAddress`).
pub fn is_home_address(addr: &str) -> bool {
    ip_of(&plain_address(addr))
        .is_some_and(|ip| HOME.iter().any(|(n, b)| Net(*n, *b).contains(&ip)))
}

/// The default trusted proxies (`DEFAULT_PROXIES`).
pub const DEFAULT_PROXIES: &str = "127.0.0.0/8, ::1/128, 172.16.0.0/12";

/// PLENTY_TRUSTED_PROXIES read (`parseProxies`): the ranges, and the parts that aren't addresses.
pub struct Proxies {
    nets: Vec<Net>,
    /// What was left out.
    pub bad: Vec<String>,
}

impl Proxies {
    /// Reads a list like "172.18.0.5, 192.168.1.2/32".
    pub fn parse(list: &str) -> Proxies {
        let mut nets = Vec::new();
        let mut bad = Vec::new();
        for part in list
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|p| !p.is_empty())
        {
            let (net, bits) = match part.split_once('/') {
                Some((n, b)) => (n, Some(b)),
                None => (part, None),
            };
            let ip = ip_of(&plain_address(net));
            let max = if matches!(ip, Some(IpAddr::V6(_))) {
                128
            } else {
                32
            };
            let bits = match bits {
                None => Some(max),
                Some(b) => b
                    .parse::<f64>()
                    .ok()
                    .filter(|f| f.fract() == 0.0 && *f >= 0.0 && *f <= f64::from(max))
                    .map(|f| f as u8),
            };
            match (ip, bits) {
                (Some(ip), Some(b)) => nets.push(Net(ip, b)),
                _ => bad.push(part.to_string()),
            }
        }
        Proxies { nets, bad }
    }

    /// Is this address one of them?
    pub fn check(&self, addr: &str) -> bool {
        ip_of(&plain_address(addr)).is_some_and(|ip| self.nets.iter().any(|n| n.contains(&ip)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_addresses_as_net_mjs_says() {
        for a in [
            "192.168.1.5",
            "10.0.0.1",
            "[::1]:8787",
            "::ffff:192.168.1.5",
            "100.64.1.2",
            "fe80::1%eth0",
            "127.0.0.1:80",
        ] {
            assert!(is_home_address(a), "{a}");
        }
        for a in ["203.0.113.1", "8.8.8.8", "nas.local", "", "2001:db8::1"] {
            assert!(!is_home_address(a), "{a}");
        }
    }

    #[test]
    fn proxies_as_parse_proxies_reads_them() {
        let p = Proxies::parse("172.18.0.5, 10.0.0.0/8 nonsense 1.2.3.4/33");
        assert_eq!(
            p.bad,
            vec!["nonsense".to_string(), "1.2.3.4/33".to_string()]
        );
        assert!(p.check("10.9.9.9") && p.check("::ffff:172.18.0.5") && !p.check("172.18.0.6"));
        assert!(Proxies::parse(DEFAULT_PROXIES).check("172.20.1.1"));
    }
}
