use super::super::model::{DIRECT, PROXY, RecoveryIntent, Snapshot};

/// Relinquish committed ownership without re-enabling a previous manual proxy.
/// Inactive strings/blobs are deliberately preserved, never used as permission
/// to rewrite the user's settings. PAC/policy/type validation is still mandatory.
pub(super) fn verified_direct(intent: &RecoveryIntent, current: &Snapshot) -> bool {
    let Some(observed) = &intent.observed else {
        return false;
    };
    let typed_enable = |snapshot: &Snapshot, enabled: bool| {
        snapshot
            .values
            .first()
            .and_then(Option::as_ref)
            .is_some_and(|value| value.kind == 4 && value.bytes == u32::from(enabled).to_le_bytes())
    };
    !intent.restoring
        && (intent.original.effective.flags == DIRECT
            || ([PROXY, DIRECT | PROXY].contains(&intent.original.effective.flags)
                && typed_enable(&intent.original, true)
                && !intent.original.effective.server.is_empty()))
        && intent.original.effective.pac_url.is_empty()
        && intent.target.flags == (DIRECT | PROXY)
        && intent.target.pac_url.is_empty()
        && observed.effective == intent.target
        && observed.guards == intent.original.guards
        && typed_enable(observed, true)
        && current.effective.flags == DIRECT
        && current.effective.pac_url.is_empty()
        && current.guards == intent.original.guards
        && typed_enable(current, false)
}

/// A supported manual successor can take ownership without us ever restoring
/// over it. Require consistent WinINet and typed registry readback, and reject
/// partial handoffs that still route any protocol to our listener.
pub(super) fn verified_successor(intent: &RecoveryIntent, current: &Snapshot) -> bool {
    let Some(observed) = &intent.observed else {
        return false;
    };
    if intent.restoring
        || observed.effective != intent.target
        || observed.guards != current.guards
        || current.guards != intent.original.guards
        || !current.effective.pac_url.is_empty()
        || ![PROXY, DIRECT | PROXY].contains(&current.effective.flags)
        || !current
            .values
            .first()
            .and_then(Option::as_ref)
            .is_some_and(|v| v.kind == 4 && v.bytes == 1u32.to_le_bytes())
    {
        return false;
    }
    let server = &current.effective.server;
    let Some(raw) = current.values.get(1).and_then(Option::as_ref) else {
        return false;
    };
    let registry: Vec<u8> = server
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    if raw.kind != 1 || raw.bytes != registry {
        return false;
    }
    let Some(port) = intent
        .target
        .server
        .rsplit_once(':')
        .and_then(|(_, p)| p.parse::<u16>().ok())
    else {
        return false;
    };
    let mut found = false;
    for item in server.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let endpoint = item.split_once('=').map_or(item, |(_, value)| value.trim());
        let Some((host, p)) = endpoint.rsplit_once(':') else {
            return false;
        };
        if host.trim().is_empty() || !p.parse::<u16>().is_ok_and(|n| n != 0 && n != port) {
            return false;
        }
        found = true;
    }
    found
}
