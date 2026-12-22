use std::net::Ipv4Addr;

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

#[derive(Debug, Clone)]
pub struct AddressOption {
    pub name: String,
    pub ip: String,
}

/// Returns non-loopback IPv4 addresses, preferring LAN adapters and then VPNs.
pub fn local_ipv4_addresses() -> Vec<AddressOption> {
    let mut list: Vec<AddressOption> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|iface| match iface.addr {
            if_addrs::IfAddr::V4(v4) => {
                if v4.ip.is_loopback() || v4.ip.is_link_local() || v4.ip.is_unspecified() {
                    None
                } else {
                    Some(AddressOption {
                        name: iface.name,
                        ip: v4.ip.to_string(),
                    })
                }
            }
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect();
    list.sort_by(|a, b| {
        interface_rank(&a.name, &a.ip)
            .cmp(&interface_rank(&b.name, &b.ip))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.ip.cmp(&b.ip))
    });
    list.dedup_by(|a, b| a.ip == b.ip);
    list
}

fn interface_rank(name: &str, ip: &str) -> u8 {
    let lower = name.to_lowercase();
    if lower.contains("wi-fi")
        || lower.contains("wifi")
        || lower.contains("wlan")
        || (lower.contains("ethernet") && !lower.contains("vethernet"))
    {
        return 0;
    }
    if let Ok(addr) = ip.parse::<Ipv4Addr>() {
        let octets = addr.octets();
        if lower.contains("nord")
            || lower.contains("tailscale")
            || lower.contains("wireguard")
            || (octets[0] == 100 && (64..=127).contains(&octets[1]))
        {
            return 1;
        }
        if octets[0] == 192 && octets[1] == 168 {
            return 0;
        }
    } else if lower.contains("nord")
        || lower.contains("tailscale")
        || lower.contains("wireguard")
    {
        return 1;
    }
    2
}

/// Builds the URI encoded in the host QR code.
pub fn payload(ip: &str, port: u16, host_id: &str, host_name: &str) -> String {
    format!(
        "r2p://connect?host={}&port={}&id={}&name={}",
        ip,
        port,
        percent_encode(host_id),
        percent_encode(host_name)
    )
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// Renders the payload as a QR texture with a six-module quiet zone.
pub fn texture(ctx: &egui::Context, payload: &str) -> Option<TextureHandle> {
    let code = qrcodegen::QrCode::encode_text(payload, qrcodegen::QrCodeEcc::Medium).ok()?;
    let border = 6usize;
    let modules = code.size() as usize + border * 2;
    let scale = (256 / modules).max(2);
    let size = modules * scale;
    let dark = Color32::from_rgb(0x0F, 0x11, 0x15);
    let mut rgba = vec![255u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let mx = x / scale;
            let my = y / scale;
            let in_code = mx >= border && my >= border;
            let is_dark = in_code
                && code.get_module((mx - border) as i32, (my - border) as i32);
            if is_dark {
                let index = (y * size + x) * 4;
                rgba[index] = dark.r();
                rgba[index + 1] = dark.g();
                rgba[index + 2] = dark.b();
            }
        }
    }
    let image = ColorImage::from_rgba_unmultiplied([size, size], &rgba);
    Some(ctx.load_texture("host-connect-qr", image, TextureOptions::NEAREST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_encodes_name_and_host_id() {
        let text = payload("192.0.2.10", 47820, "host-1", "r2p Host");
        assert_eq!(
            text,
            "r2p://connect?host=192.0.2.10&port=47820&id=host-1&name=r2p%20Host"
        );
    }

    #[test]
    fn payload_encodes_reserved_characters() {
        let text = payload("203.0.113.5", 1234, "a&b=c", "Room 2");
        assert!(text.contains("id=a%26b%3Dc"));
        assert!(text.contains("name=Room%202"));
    }
}
