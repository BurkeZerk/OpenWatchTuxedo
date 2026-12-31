// Keep the cross-compile step independent of the user's runtime prefix.
pub const MOUSE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/padmouse.dll"));
