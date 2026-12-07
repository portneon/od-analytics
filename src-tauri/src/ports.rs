use std::net::TcpListener;

/// Tries to bind `preferred` on loopback; if something else already holds it, falls
/// back to an OS-assigned free port instead of hard-failing. There's a small
/// bind-then-drop-then-reuse race (acceptable here: a desktop app binding its own
/// local ports, not a multi-tenant server), matching the fixed-port-with-fallback
/// behavior described in the packaging plan.
pub fn pick_port(preferred: u16) -> u16 {
    if TcpListener::bind(("127.0.0.1", preferred)).is_ok() {
        return preferred;
    }
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .map(|addr| addr.port())
        .unwrap_or(preferred)
}
