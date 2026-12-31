//! A message from a peer, through the wallet's own decoders (`tachys_net::wire`) and through the vendored codec's
//! beside them: the first byte says which. A panic in either is a find, and so is the two disagreeing on whether
//! the bytes are a message, or on how much of them is the handshake.
#![no_main]
use ergo_p2p::{handshake as vh, message as vm};
use libfuzzer_sys::fuzz_target;
use tachys_net::wire;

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
            let (ours, theirs) = (
                wire::deserialize_modifiers(body),
                vm::deserialize_modifiers(body),
            );
            // a kind the vendored codec does not know it refuses, where the reference node takes any byte for the
            // kind, as the wallet's reader does: there is nothing to hold ours to
            if body.first().is_some_and(|kind| ![101, 102, 104, 108, 2].contains(kind)) {
                assert!(theirs.is_err());
                return;
            }
            assert_eq!(
                ours.as_ref().ok().map(|d| (d.type_id, &d.modifiers)),
                theirs.as_ref().ok().map(|d| (d.type_id, &d.modifiers))
            );
        }
        2 => {
            let ours = wire::deserialize_sync_info(body).ok().map(|s| match s {
                wire::SyncInfo::V1 { header_ids } => {
                    (1, header_ids.iter().map(|id| id.to_vec()).collect::<Vec<_>>())
                }
                wire::SyncInfo::V2 { headers } => (2, headers),
            });
            let theirs = vm::deserialize_sync_info(body).ok().map(|s| match s {
                vm::SyncInfo::V1 { header_ids } => {
                    (1, header_ids.iter().map(|id| id.to_vec()).collect::<Vec<_>>())
                }
                vm::SyncInfo::V2 { headers } => (2, headers),
            });
            assert_eq!(ours, theirs);
        }
        3 => {
            let (ours, theirs) = (
                wire::deserialize_handshake_with_consumed(body),
                vh::deserialize_handshake_with_consumed(body),
            );
            assert_eq!(
                ours.as_ref().ok().map(|(h, used)| (
                    h.time,
                    &h.peer_spec.agent_name,
                    &h.peer_spec.node_name,
                    h.peer_spec.features.len(),
                    *used
                )),
                theirs.as_ref().ok().map(|(h, used)| (
                    h.time,
                    &h.peer_spec.agent_name,
                    &h.peer_spec.node_name,
                    h.peer_spec.features.len(),
                    *used
                ))
            );
            // and the whole of it: each one's handshake written out again by its own writer is the same bytes (the
            // version, the declared address and every feature are in them)
            if let (Ok((a, _)), Ok((b, _))) = (&ours, &theirs) {
                assert_eq!(wire::serialize_handshake(a), vh::serialize_handshake(b));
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
