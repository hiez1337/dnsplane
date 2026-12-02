use anyhow::{Context, Result, bail};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::Url;

/// Validates a canonical IPv4 or IPv6 address with no surrounding whitespace or extra tokens.
pub fn validate_ip_addr(raw: &str) -> Result<IpAddr> {
    if raw.is_empty() || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("invalid IP address '{raw}'");
    }
    raw.parse::<IpAddr>()
        .with_context(|| format!("invalid IP address '{raw}'"))
}

/// Validates that `raw` is a valid IPv4 or IPv6 address matching `family` (`"ipv4"` or `"ipv6"`).
pub fn validate_ip_for_family(raw: &str, family: &str) -> Result<IpAddr> {
    if raw.is_empty() || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("invalid {family} address '{raw}'");
    }
    match family {
        "ipv4" => raw
            .parse::<Ipv4Addr>()
            .map(IpAddr::V4)
            .with_context(|| format!("invalid ipv4 address '{raw}'")),
        "ipv6" => raw
            .parse::<Ipv6Addr>()
            .map(IpAddr::V6)
            .with_context(|| format!("invalid ipv6 address '{raw}'")),
        _ => bail!("invalid address family '{family}' (expected ipv4 or ipv6)"),
    }
}

/// Validates a Windows interface GUID in braced `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}` form.
pub fn validate_interface_guid(raw: &str) -> Result<&str> {
    let bytes = raw.as_bytes();
    if bytes.len() != 38 || bytes[0] != b'{' || bytes[37] != b'}' {
        bail!("invalid Windows interface GUID '{raw}'");
    }
    for (idx, &b) in bytes[1..37].iter().enumerate() {
        let is_hyphen_pos = matches!(idx, 8 | 13 | 18 | 23);
        if is_hyphen_pos {
            if b != b'-' {
                bail!("invalid Windows interface GUID '{raw}'");
            }
        } else if !b.is_ascii_hexdigit() {
            bail!("invalid Windows interface GUID '{raw}'");
        }
    }
    Ok(raw)
}

/// Validates a Windows DoH URI template (`https://...`, optionally ending with `{?dns}`).
pub fn validate_doh_template(raw: &str) -> Result<&str> {
    if raw.is_empty()
        || raw.chars().any(|c| c.is_whitespace() || c.is_control())
        || raw.contains('\\')
        || raw.contains('"')
    {
        bail!("invalid DoH template '{raw}'");
    }
    let for_parse = raw.replace("{?dns}", "");
    let parsed = Url::parse(&for_parse).with_context(|| format!("invalid DoH template '{raw}'"))?;
    if parsed.scheme() != "https" || parsed.host_str().is_none_or(|h| h.is_empty()) {
        bail!("DoH template must use https:// with a valid hostname: '{raw}'");
    }
    Ok(raw)
}

/// Validates an NRPT `DnsPolicyConfig` registry subkey name (no path separators, traversal, or control chars).
pub fn validate_nrpt_subkey_name(raw: &str) -> Result<&str> {
    if raw.is_empty()
        || raw.len() > 255
        || raw == "."
        || raw == ".."
        || raw.contains("..")
        || raw.contains('\\')
        || raw.contains('/')
        || raw.chars().any(|c| c.is_control())
    {
        bail!("invalid NRPT subkey name '{raw}'");
    }
    Ok(raw)
}

/// Validates a Windows network adapter friendly name passed to `netsh`.
pub fn validate_adapter_name(raw: &str) -> Result<&str> {
    if raw.trim().is_empty() || raw.len() > 256 || raw.chars().any(|c| c.is_control()) {
        bail!("invalid network adapter name '{raw}'");
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ip_addresses_and_families() {
        assert!(validate_ip_addr("1.1.1.1").is_ok());
        assert!(validate_ip_addr("2606:4700:4700::1111").is_ok());
        assert!(validate_ip_addr("1.1.1.1 extra").is_err());
        assert!(validate_ip_addr("..\\evil").is_err());

        assert!(validate_ip_for_family("127.0.0.53", "ipv4").is_ok());
        assert!(validate_ip_for_family("::1", "ipv4").is_err());
        assert!(validate_ip_for_family("::1", "ipv6").is_ok());
        assert!(validate_ip_for_family("1.1.1.1", "ipv6").is_err());
        assert!(validate_ip_for_family("1.1.1.1", "icmp").is_err());
    }

    #[test]
    fn validates_windows_interface_guids() {
        assert!(validate_interface_guid("{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}").is_ok());
        assert!(validate_interface_guid("A1B2C3D4-E5F6-7890-ABCD-EF1234567890").is_err());
        assert!(validate_interface_guid(r"{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}\..\Run").is_err());
        assert!(validate_interface_guid("{ZZZZZZZZ-E5F6-7890-ABCD-EF1234567890}").is_err());
        assert!(validate_interface_guid("").is_err());
    }

    #[test]
    fn validates_doh_templates_and_nrpt_subkeys() {
        assert!(validate_doh_template("https://cloudflare-dns.com/dns-query").is_ok());
        assert!(validate_doh_template("https://dns.google/dns-query{?dns}").is_ok());
        assert!(validate_doh_template("http://dns.google/dns-query").is_err());
        assert!(validate_doh_template("https://dns.google/dns-query foo=bar").is_err());
        assert!(validate_doh_template("https://dns.google/dns-query\"bad").is_err());

        assert!(validate_nrpt_subkey_name("{12345678-1234-1234-1234-1234567890ab}").is_ok());
        assert!(validate_nrpt_subkey_name("dnsplane-rule-1").is_ok());
        assert!(validate_nrpt_subkey_name("").is_err());
        assert!(validate_nrpt_subkey_name("..").is_err());
        assert!(validate_nrpt_subkey_name(r"sub\key").is_err());
        assert!(validate_nrpt_subkey_name("sub/key").is_err());
        assert!(validate_nrpt_subkey_name("bad\nname").is_err());

        assert!(validate_adapter_name("Wi-Fi").is_ok());
        assert!(validate_adapter_name("Ethernet (Intel)").is_ok());
        assert!(validate_adapter_name("   ").is_err());
        assert!(validate_adapter_name("bad\r\nname").is_err());
    }
}
