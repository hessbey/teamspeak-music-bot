//! Visitor address: trusted proxy hops, per-address limit keys and allowed networks.

use super::*;

/// Key for per-address limits: the whole IPv4 address, or the /64 prefix of an IPv6 address (a
/// single machine usually has a whole /64).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IpKey {
	V4(u32),
	V6(u64),
}

impl fmt::Display for IpKey {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match *self {
			IpKey::V4(a) => write!(f, "{}", Ipv4Addr::from(a)),
			IpKey::V6(p) => write!(f, "{}/64", Ipv6Addr::from(u128::from(p) << 64)),
		}
	}
}

/// Limit key for an address (an IPv4-mapped IPv6 address is reduced to the IPv4 address).
pub fn limit_key(ip: IpAddr) -> IpKey {
	match ip.to_canonical() {
		IpAddr::V4(a) => IpKey::V4(u32::from(a)),
		IpAddr::V6(a) => IpKey::V6((u128::from(a) >> 64) as u64),
	}
}

/// One header address: `1.2.3.4`, `1.2.3.4:5678`, `2001:db8::1` or `[2001:db8::1]:443`.
fn parse_hop(s: &str) -> Option<IpAddr> {
	let s = s.trim().trim_matches('"');
	if let Ok(ip) = s.parse::<IpAddr>() {
		return Some(ip.to_canonical());
	}
	if let Ok(sa) = s.parse::<SocketAddr>() {
		return Some(sa.ip().to_canonical());
	}
	s.strip_prefix('[')?.strip_suffix(']')?.parse::<IpAddr>().ok().map(|ip| ip.to_canonical())
}

/// Visitor address: the peer's, or, if the peer is a trusted proxy, the last X-Forwarded-For hop
/// that is not a trusted proxy. Always canonical (IPv4-mapped → IPv4). Only one header counts and
/// X-Real-IP is ignored: the proxy must append to (or replace) X-Forwarded-For, otherwise the
/// visitor could put any address they like in it.
pub fn client_ip(peer: IpAddr, headers: &HeaderMap, trusted: &[IpNet]) -> IpAddr {
	let peer = peer.to_canonical();
	let is_trusted = |ip: &IpAddr| trusted.iter().any(|n| n.contains(ip));
	if !is_trusted(&peer) {
		return peer;
	}
	let mut hops = Vec::new();
	for v in headers.get_all("x-forwarded-for") {
		let Ok(v) = v.to_str() else { return peer };
		hops.extend(v.split(',').map(str::trim).filter(|h| !h.is_empty()));
	}
	// Each proxy appends the address that contacted it: walk back up the chain while the address
	// belongs to a trusted proxy (the start of the list cannot be verified).
	let mut found = peer;
	for hop in hops.iter().rev() {
		let Some(ip) = parse_hop(hop) else { return peer };
		found = ip;
		if !is_trusted(&ip) {
			break;
		}
	}
	found
}

/// List of CIDR networks (unreadable entries are skipped: they are rejected when settings are saved).
pub(super) fn parse_nets(list: &[String]) -> Vec<IpNet> {
	list.iter().filter_map(|n| n.trim().parse().ok()).collect()
}
