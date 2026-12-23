//! Messages for a proxy.

/// Asks the proxy to move the player: two strings as Java writes them.
pub(crate) fn connect(server: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for text in ["Connect", server] {
        let len = u16::try_from(text.len()).unwrap_or(0);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(text.as_bytes().get(..usize::from(len)).unwrap_or_default());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_proxy_message() {
        assert_eq!(connect("hub"), b"\0\x07Connect\0\x03hub");
    }
}
