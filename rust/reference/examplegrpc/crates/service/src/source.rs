//! Address of the client.

use std::net::IpAddr;

use anyhow::ensure;
use axum::http::HeaderMap;
use ipnet::IpNet;

/// Reads a network of trusted proxies.
///
/// # Errors
///
/// Refuses a network of all addresses. Each caller could then choose its own.
pub(crate) fn network(raw: &str) -> anyhow::Result<IpNet> {
    let network: IpNet = raw.trim().parse()?;
    ensure!(network.prefix_len() > 0, "must not contain every address");
    Ok(network)
}

/// Returns the address of the client.
///
/// Each proxy appends the address that it saw. The last address that is not a
/// trusted proxy is therefore the client. A client can forge everything before
/// it.
pub(crate) fn client_address(peer: IpAddr, headers: &HeaderMap, trusted: &[IpNet]) -> IpAddr {
    let values = headers.get_all("x-forwarded-for").iter().rev();
    let mut hops = values
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.rsplit(','))
        .map(|hop| hop.trim().parse::<IpAddr>());
    let mut client = peer.to_canonical();
    while trusted.iter().any(|network| network.contains(&client)) {
        let Some(Ok(hop)) = hops.next() else { break };
        client = hop.to_canonical();
    }
    client
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_trusted_proxies_name_the_client() {
        let trusted = ["10.0.0.0/8".parse().unwrap(), "fd00::/8".parse().unwrap()];
        for (peer, forwarded, expected) in [
            ("203.0.113.9", &["198.51.100.1"][..], "203.0.113.9"),
            ("10.0.0.1", &["198.51.100.1"], "198.51.100.1"),
            ("::ffff:10.0.0.1", &["198.51.100.1"], "198.51.100.1"),
            (
                "10.0.0.1",
                &["1.1.1.1, 198.51.100.1, 10.0.0.2"],
                "198.51.100.1",
            ),
            (
                "10.0.0.1",
                &["1.1.1.1", "198.51.100.1, fd00::2"],
                "198.51.100.1",
            ),
            ("10.0.0.1", &["198.51.100.1, unknown"], "10.0.0.1"),
            ("10.0.0.1", &[], "10.0.0.1"),
        ] {
            let mut headers = HeaderMap::new();
            for value in forwarded {
                headers.append("x-forwarded-for", value.parse().unwrap());
            }
            let client = client_address(peer.parse().unwrap(), &headers, &trusted);
            assert_eq!(client.to_string(), expected, "{peer} {forwarded:?}");
        }
    }
}
