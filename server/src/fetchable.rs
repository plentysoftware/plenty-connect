//! Addresses the server must not fetch for people (`src/net.mjs` `fetchableAddress`): private networks, this host,
//! reserved ranges, and cloud metadata services never, even for an admin.

use crate::net::{ip_of, plain_address};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const BLOCKED_V4: [([u8; 4], u8); 15] = [
    ([0, 0, 0, 0], 8),
    ([10, 0, 0, 0], 8),
    ([100, 64, 0, 0], 10),
    ([127, 0, 0, 0], 8),
    ([169, 254, 0, 0], 16),
    ([172, 16, 0, 0], 12),
    ([192, 0, 0, 0], 24),
    ([192, 0, 2, 0], 24),
    ([192, 88, 99, 0], 24),
    ([192, 168, 0, 0], 16),
    ([198, 18, 0, 0], 15),
    ([198, 51, 100, 0], 24),
    ([203, 0, 113, 0], 24),
    ([224, 0, 0, 0], 4),
    ([240, 0, 0, 0], 4),
];
const BLOCKED_V6: [([u16; 8], u8); 11] = [
    ([0, 0, 0, 0, 0, 0, 0, 0], 128),
    ([0, 0, 0, 0, 0, 0, 0, 1], 128),
    ([0x64, 0xff9b, 1, 0, 0, 0, 0, 0], 48),
    ([0x100, 0, 0, 0, 0, 0, 0, 0], 64),
    ([0x2001, 0, 0, 0, 0, 0, 0, 0], 32),
    ([0x2001, 0xdb8, 0, 0, 0, 0, 0, 0], 32),
    ([0x2002, 0, 0, 0, 0, 0, 0, 0], 16),
    ([0xfc00, 0, 0, 0, 0, 0, 0, 0], 7),
    ([0xfe80, 0, 0, 0, 0, 0, 0, 0], 10),
    ([0xfec0, 0, 0, 0, 0, 0, 0, 0], 10),
    ([0xff00, 0, 0, 0, 0, 0, 0, 0], 8),
];
const NEVER: [&str; 4] = [
    "169.254.169.254",
    "169.254.170.2",
    "fd00:ec2::254",
    "100.100.100.200",
];

fn in_v4(a: Ipv4Addr) -> bool {
    let x = u32::from(a);
    BLOCKED_V4.iter().any(|(n, b)| {
        let mask = if *b == 0 {
            0
        } else {
            u32::MAX << (32 - u32::from(*b))
        };
        x & mask == u32::from(Ipv4Addr::from(*n)) & mask
    })
}

fn in_v6(a: Ipv6Addr) -> bool {
    let x = u128::from(a);
    BLOCKED_V6.iter().any(|(n, b)| {
        let mask = if *b == 0 {
            0
        } else {
            u128::MAX << (128 - u32::from(*b))
        };
        x & mask == u128::from(Ipv6Addr::from(*n)) & mask
    })
}

/// May the server fetch from this address? `home`: home and private addresses too (what an admin set up).
pub fn fetchable_address(addr: &str, home: bool) -> bool {
    let a = plain_address(addr).to_lowercase();
    let Some(ip) = ip_of(&a) else { return false };
    let never = NEVER.iter().any(|n| ip_of(n) == Some(ip));
    if never || a == "0.0.0.0" || a == "::" {
        return false;
    }
    if let IpAddr::V6(v6) = ip {
        let g = v6.segments();
        let zero = |n: usize| g.iter().take(n).all(|x| *x == 0);
        let (g5, g6, g7) = (
            g.get(5).copied().unwrap_or(0),
            g.get(6).copied().unwrap_or(0),
            g.get(7).copied().unwrap_or(0),
        );
        let nat64 = g.first() == Some(&0x64)
            && g.get(1) == Some(&0xff9b)
            && g.iter().skip(2).take(4).all(|x| *x == 0);
        if (zero(5) && g5 == 0xffff) || (zero(6) && (g6 != 0 || g7 > 1)) || nat64 {
            let v4 = Ipv4Addr::new(
                (g6 >> 8) as u8,
                (g6 & 255) as u8,
                (g7 >> 8) as u8,
                (g7 & 255) as u8,
            );
            return fetchable_address(&v4.to_string(), home);
        }
    }
    if home {
        return true;
    }
    match ip {
        IpAddr::V4(v4) => !in_v4(v4),
        IpAddr::V6(v6) => !in_v6(v6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_net_mjs_says() {
        for a in [
            "10.1.2.3",
            "172.17.0.1",
            "192.168.1.1",
            "100.64.0.1",
            "fd00::1",
            "fe80::1",
            "::1",
            "0.0.0.0",
            "::ffff:10.0.0.1",
            "64:ff9b::a9fe:a9fe",
        ] {
            assert!(!fetchable_address(a, false), "{a}");
        }
        for a in ["1.1.1.1", "2606:4700:4700::1111", "8.8.8.8"] {
            assert!(fetchable_address(a, false), "{a}");
        }
        assert!(fetchable_address("192.168.1.1", true));
        assert!(
            !fetchable_address("169.254.169.254", true),
            "cloud metadata, never"
        );
    }
}
