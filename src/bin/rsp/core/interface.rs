use super::metrics::safe;
use std::{ffi::CStr, fs, net::Ipv4Addr};
fn ipv4(name: &str) -> Option<Ipv4Addr> {
    // getifaddrs owns the linked list and its sockaddr values until freeifaddrs.
    unsafe {
        let mut head = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return None;
        }
        let mut p = head;
        let mut ip = None;
        while let Some(a) = p.as_ref() {
            if !a.ifa_addr.is_null()
                && (*a.ifa_addr).sa_family as i32 == libc::AF_INET
                && !a.ifa_name.is_null()
                && CStr::from_ptr(a.ifa_name).to_bytes() == name.as_bytes()
            {
                let addr = &*a.ifa_addr.cast::<libc::sockaddr_in>();
                ip = Some(Ipv4Addr::from(addr.sin_addr.s_addr.to_ne_bytes()));
                break;
            }
            p = a.ifa_next;
        }
        libc::freeifaddrs(head);
        ip
    }
}

#[derive(Default)]
pub struct Interface {
    pub address: String,
    pub mac: String,
    pub state: String,
}
impl Interface {
    pub fn read(name: &str) -> Self {
        let net = |file: &str| {
            safe(&fs::read_to_string(format!("/sys/class/net/{name}/{file}")).unwrap_or_default())
        };
        Self {
            address: ipv4(name)
                .map(|ip| ip.to_string())
                .unwrap_or_else(|| "—".into()),
            mac: net("address"),
            state: net("operstate"),
        }
    }
}
