//! A message from a peer, through the wallet's own decoders (`tachys_net::wire`) and through the vendored codec's
//! beside them: the first byte says which. A panic in either is a find, and so is the two disagreeing on whether
//! the bytes are a message, or on how much of them is the handshake. The vendored codec is another node's and not the
//! reference node's: where the two are known to read otherwise (findings 79 and 80) the wallet is held to the
//! reference's rule here, as it is in `crates/tachys-net/tests/wire.rs`, which says what each rule rests on.
#![no_main]
use ergo_p2p::{handshake as vh, message as vm};
use libfuzzer_sys::fuzz_target;
use tachys_net::wire;

/// The kinds of thing the vendored codec knows; the reference node and the wallet take any byte for the kind.
fn known_kind(kind: u8) -> bool {
    [101, 102, 104, 108, 2].contains(&kind)
}

/// The bytes with the declared address's "one follows" byte made 1 if it is any byte but nought (the reference takes
/// any such byte, the copy only 1), and whether the address is one the reference refuses and the copy reads: not four
/// bytes or sixteen, or a port over 65535.
fn declared_address_for_the_copy(data: &[u8]) -> (Vec<u8>, bool) {
    let mut r = wire::Reader::new(data);
    let mut marker = || -> Result<u8, wire::Malformed> {
        r.get_u64()?;
        let n = r.get_u8()? as usize;
        r.get_bytes(n)?;
        r.get_bytes(3)?;
        let n = r.get_u8()? as usize;
        r.get_bytes(n)?;
        r.get_u8()
    };
    let mut for_copy = data.to_vec();
    match marker() {
        Ok(0) | Err(_) => (for_copy, false),
        Ok(_) => {
            for_copy[r.position() - 1] = 1;
            let refused = match r.get_u8().map(|len| (len as usize).checked_sub(4)) {
                Ok(Some(len)) => {
                    (len != 4 && len != 16)
                        || r.get_bytes(len).is_ok()
                            && r.get_u32_exact().is_ok_and(|port| port > 65535)
                }
                _ => false,
            };
            (for_copy, refused)
        }
    }
}

/// A feature read by both is the same feature, but: bytes that are a feature's and not exactly as it is written, which
/// the reference reads as the feature and the copy keeps as they came; a local address with a port over 65535 and a
/// mode of a state that is neither 0 nor 1, which the reference drops and the copy reads.
fn feature_alike(ours: &wire::PeerFeature, theirs: &vh::PeerFeature) -> bool {
    use vh::PeerFeature as T;
    use wire::PeerFeature as O;
    match (ours, theirs) {
        (O::LocalAddress { addr, port }, T::LocalAddress { addr: a, port: p }) => addr == a && port == p,
        (O::SessionId { magic, session_id }, T::SessionId { magic: m, session_id: i }) => {
            magic == m && session_id == i
        }
        (O::RestApiUrl { url }, T::RestApiUrl { url: u }) => url == u,
        (
            O::Mode { state_type, verify_tx, nipopow, blocks_to_keep },
            T::Mode { state_type: s, verify_tx: v, nipopow: n, blocks_to_keep: b },
        ) => state_type == s && verify_tx == v && nipopow == n && blocks_to_keep == b,
        (O::Unknown { feature_id, data }, T::Unknown { feature_id: f, data: d }) => feature_id == f && data == d,
        (O::Unknown { feature_id: 2, .. }, T::LocalAddress { port, .. }) => *port > 65535,
        (O::Unknown { feature_id: 16, .. }, T::Mode { state_type, .. }) => *state_type > 1,
        (typed, T::Unknown { feature_id, .. }) => {
            !matches!(typed, O::Unknown { .. }) && [2, 3, 4, 16].contains(feature_id)
        }
        _ => false,
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((which, body)) = data.split_first() else {
        return;
    };
    match which % 7 {
        0 => {
            let (ours, theirs) = (wire::deserialize_inv(body), vm::deserialize_inv(body));
            assert_eq!(
                ours.as_ref().ok().map(|d| (d.type_id, &d.ids)),
                theirs.as_ref().ok().map(|d| (d.type_id, &d.ids))
            );
        }
        1 => {
            let ours = wire::deserialize_modifiers(body).ok();
            // a kind the vendored codec does not know it refuses, whatever follows: the wallet reads such a message
            // exactly as it reads the same bytes under a kind the copy knows
            let mut as_headers = body.to_vec();
            if let Some(kind) = as_headers.first_mut().filter(|k| !known_kind(**k)) {
                assert!(vm::deserialize_modifiers(body).is_err());
                *kind = 101;
                let same = wire::deserialize_modifiers(&as_headers).ok();
                assert_eq!(
                    ours.as_ref().map(|m| &m.modifiers),
                    same.as_ref().map(|m| &m.modifiers)
                );
                assert!(ours.as_ref().is_none_or(|m| m.type_id == body[0]));
            }
            let ours = wire::deserialize_modifiers(&as_headers).ok();
            let theirs = vm::deserialize_modifiers(&as_headers).ok();
            // a message of none: read as none here and by the reference node, refused by the copy
            if ours.as_ref().is_some_and(|m| m.modifiers.is_empty()) {
                assert!(theirs.is_none());
                return;
            }
            // the last bytes under the largest message (anything within 64 of it is let through here): the reference
            // counts the id and the bytes of each modifier, the copy the four of its length as well
            if ours.is_some() && theirs.is_none() && as_headers.len() > 8_194_304 - 64 {
                return;
            }
            assert_eq!(
                ours.as_ref().map(|d| (d.type_id, &d.modifiers)),
                theirs.as_ref().map(|d| (d.type_id, &d.modifiers))
            );
        }
        2 => {
            let ours = wire::deserialize_sync_info(body).ok().map(|s| match s {
                wire::SyncInfo::V1 { header_ids } => {
                    (1, header_ids.iter().map(|id| id.to_vec()).collect::<Vec<_>>())
                }
                wire::SyncInfo::V2 { headers } => (2, headers),
            });
            // no ids and one byte more: the older form with none, whatever the byte, to the reference node; the copy
            // takes any byte after the nought for the start of the newer form
            let mut front = wire::Reader::new(body);
            if front.get_u16() == Ok(0) && front.remaining() == 1 {
                assert_eq!(ours, Some((1, vec![])));
                return;
            }
            let theirs = vm::deserialize_sync_info(body).ok().map(|s| match s {
                vm::SyncInfo::V1 { header_ids } => {
                    (1, header_ids.iter().map(|id| id.to_vec()).collect::<Vec<_>>())
                }
                vm::SyncInfo::V2 { headers } => (2, headers),
            });
            assert_eq!(ours, theirs);
        }
        3 => {
            let ours = wire::deserialize_handshake_with_consumed(body);
            let (for_copy, refused_by_the_reference) = declared_address_for_the_copy(body);
            if refused_by_the_reference {
                assert!(ours.is_err());
                return;
            }
            let theirs = vh::deserialize_handshake_with_consumed(&for_copy);
            assert_eq!(
                ours.as_ref().ok().map(|(h, used)| (
                    h.time,
                    &h.peer_spec.agent_name,
                    &h.peer_spec.node_name,
                    (h.peer_spec.version.major, h.peer_spec.version.minor, h.peer_spec.version.patch),
                    h.peer_spec.declared_address.as_ref().map(|a| (&a.addr, a.port)),
                    h.peer_spec.features.len(),
                    *used
                )),
                theirs.as_ref().ok().map(|(h, used)| (
                    h.time,
                    &h.peer_spec.agent_name,
                    &h.peer_spec.node_name,
                    (h.peer_spec.version.major, h.peer_spec.version.minor, h.peer_spec.version.patch),
                    h.peer_spec.declared_address.as_ref().map(|a| (&a.addr, a.port)),
                    h.peer_spec.features.len(),
                    *used
                ))
            );
            // and every feature: the same, or one of the differences named above
            if let (Ok((a, _)), Ok((b, _))) = (&ours, &theirs) {
                for (x, y) in a.peer_spec.features.iter().zip(&b.peer_spec.features) {
                    assert!(feature_alike(x, y), "{x:?} here, {y:?} there");
                }
            }
        }
        4 => assert_eq!(
            wire::deserialize_nipopow_proof(body).ok(),
            vm::deserialize_nipopow_proof(body).ok()
        ),
        5 => {
            let (ours, theirs) = (
                wire::deserialize_get_nipopow_proof(body),
                vm::deserialize_get_nipopow_proof(body),
            );
            assert_eq!(
                ours.ok().map(|d| (d.m, d.k, d.header_id_opt)),
                theirs.ok().map(|d| (d.m, d.k, d.header_id_opt))
            );
        }
        _ => {
            // a frame, on the network its first four bytes name and on mainnet (so that both the right network and a
            // wrong one are read). The two agree on everything but a length over the largest message: the wallet's
            // reader refuses that itself, where the vendored one leaves it to its connection.
            for magic in [body.get(..4).map(|m| [m[0], m[1], m[2], m[3]]), Some([1, 0, 2, 4])]
                .into_iter()
                .flatten()
            {
                let ours = wire::deserialize_frame(&magic, body);
                let theirs = ergo_p2p::framing::deserialize_frame(&magic, body);
                let said = body
                    .get(5..9)
                    .map(|l| i32::from_be_bytes([l[0], l[1], l[2], l[3]]));
                if body.get(..4) == Some(&magic[..]) && said.is_some_and(|l| l > 8_194_304) {
                    assert!(ours.is_err());
                    continue;
                }
                assert_eq!(
                    ours.ok().map(|f| f.map(|(f, used)| (f.code, f.payload, used))),
                    theirs.ok().map(|f| f.map(|(f, used)| (f.code, f.payload, used)))
                );
            }
        }
    }
});
