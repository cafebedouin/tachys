//! The wallet's own codec (`src/wire.rs`) held to the vendored one it took the place of: the same bytes out for the
//! same thing, the same thing read from the same bytes, and the same bytes refused, on values and bytes made at
//! random (the same ones every run) and on valid messages damaged a byte at a time. No network beyond this machine.
//! The vendored codec is another node's, not the reference node's, and where the two are known to read otherwise the
//! tests say so and hold ours to the reference (findings 79 and 80): a modifiers message of a kind the copy does not
//! know, or of none; a feature whose bytes are not exactly its own; a declared address; sync info of no ids and one
//! byte more. What the reference does is in `what_the_reference_node_writes_and_reads_is_written_and_read_so`,
//! in bytes worked by hand from its source.
use ergo_p2p::{framing as vf, handshake as vh, message as vm, types as vt};
use ergo_primitives::reader::VlqReader;
use ergo_primitives::writer::VlqWriter;
use tachys_net::wire::*;

/// Numbers that are the same every run (xorshift64*): a failure can be run again.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
    fn id(&mut self) -> [u8; 32] {
        let mut id = [0u8; 32];
        id.copy_from_slice(&self.bytes(32));
        id
    }
    /// A number of any size: as many of its low bits as a throw of the dice says, so that small ones are as likely as large.
    fn number(&mut self) -> u64 {
        let bits = self.below(65);
        if bits == 0 {
            0
        } else {
            self.next() >> (64 - bits)
        }
    }
    /// Valid bytes with one thing wrong: a byte changed, bytes cut off the end, a byte put in, or bytes added.
    fn damaged(&mut self, good: &[u8]) -> Vec<u8> {
        let mut b = good.to_vec();
        match self.below(5) {
            0 if !b.is_empty() => {
                let at = self.below(b.len());
                b[at] = self.next() as u8;
            }
            1 if !b.is_empty() => b.truncate(self.below(b.len())),
            2 => {
                let at = self.below(b.len() + 1);
                b.insert(at, self.next() as u8);
            }
            3 => {
                let more = self.below(40);
                b.extend(self.bytes(more));
            }
            _ => {
                let at = self.below(b.len() + 1);
                b.splice(at..at, [0xFF, 0xFF, 0xFF, 0xFF, 0x7F]);
            }
        }
        b
    }
}

// ---- the vendored codec's values, as this one's ----

fn feature(f: &vh::PeerFeature) -> PeerFeature {
    match f.clone() {
        vh::PeerFeature::LocalAddress { addr, port } => PeerFeature::LocalAddress { addr, port },
        vh::PeerFeature::SessionId { magic, session_id } => {
            PeerFeature::SessionId { magic, session_id }
        }
        vh::PeerFeature::RestApiUrl { url } => PeerFeature::RestApiUrl { url },
        vh::PeerFeature::Mode {
            state_type,
            verify_tx,
            nipopow,
            blocks_to_keep,
        } => PeerFeature::Mode {
            state_type,
            verify_tx,
            nipopow,
            blocks_to_keep,
        },
        vh::PeerFeature::Unknown { feature_id, data } => PeerFeature::Unknown { feature_id, data },
    }
}
fn their_feature(f: &PeerFeature) -> vh::PeerFeature {
    match f.clone() {
        PeerFeature::LocalAddress { addr, port } => vh::PeerFeature::LocalAddress { addr, port },
        PeerFeature::SessionId { magic, session_id } => {
            vh::PeerFeature::SessionId { magic, session_id }
        }
        PeerFeature::RestApiUrl { url } => vh::PeerFeature::RestApiUrl { url },
        PeerFeature::Mode {
            state_type,
            verify_tx,
            nipopow,
            blocks_to_keep,
        } => vh::PeerFeature::Mode {
            state_type,
            verify_tx,
            nipopow,
            blocks_to_keep,
        },
        PeerFeature::Unknown { feature_id, data } => vh::PeerFeature::Unknown { feature_id, data },
    }
}
fn handshake(h: &vh::Handshake) -> Handshake {
    let s = &h.peer_spec;
    Handshake {
        time: h.time,
        peer_spec: PeerSpec {
            agent_name: s.agent_name.clone(),
            version: Version {
                major: s.version.major,
                minor: s.version.minor,
                patch: s.version.patch,
            },
            node_name: s.node_name.clone(),
            declared_address: s.declared_address.as_ref().map(|a| DeclaredAddress {
                addr: a.addr.clone(),
                port: a.port,
            }),
            features: s.features.iter().map(feature).collect(),
        },
    }
}
fn their_handshake(h: &Handshake) -> vh::Handshake {
    let s = &h.peer_spec;
    vh::Handshake {
        time: h.time,
        peer_spec: vh::PeerSpec {
            agent_name: s.agent_name.clone(),
            version: vh::Version {
                major: s.version.major,
                minor: s.version.minor,
                patch: s.version.patch,
            },
            node_name: s.node_name.clone(),
            declared_address: s.declared_address.as_ref().map(|a| vh::DeclaredAddress {
                addr: a.addr.clone(),
                port: a.port,
            }),
            features: s.features.iter().map(their_feature).collect(),
        },
    }
}
fn sync(s: &vm::SyncInfo) -> SyncInfo {
    match s.clone() {
        vm::SyncInfo::V1 { header_ids } => SyncInfo::V1 { header_ids },
        vm::SyncInfo::V2 { headers } => SyncInfo::V2 { headers },
    }
}
fn their_sync(s: &SyncInfo) -> vm::SyncInfo {
    match s.clone() {
        SyncInfo::V1 { header_ids } => vm::SyncInfo::V1 { header_ids },
        SyncInfo::V2 { headers } => vm::SyncInfo::V2 { headers },
    }
}

// ---- things made at random ----

fn text(r: &mut Rng, most: usize) -> String {
    let n = r.below(most + 1);
    (0..n)
        .map(|_| ['a', 'Z', '7', '-', ' ', 'é', '日', '🔑'][r.below(8)])
        .collect()
}
/// A port: one there can be, seven times in eight; else any number of up to 31 bits, which both codecs write and
/// only the vendored one reads back.
fn some_port(r: &mut Rng) -> u32 {
    if r.below(8) == 0 {
        r.number() as u32 & 0x7FFF_FFFF
    } else {
        r.below(65536) as u32
    }
}
fn some_feature(r: &mut Rng) -> PeerFeature {
    match r.below(6) {
        0 => PeerFeature::LocalAddress {
            addr: [
                r.next() as u8,
                r.next() as u8,
                r.next() as u8,
                r.next() as u8,
            ],
            port: some_port(r),
        },
        1 => PeerFeature::SessionId {
            magic: [
                r.next() as u8,
                r.next() as u8,
                r.next() as u8,
                r.next() as u8,
            ],
            session_id: r.next() as i64,
        },
        2 => PeerFeature::RestApiUrl {
            url: format!("http{}://{}", ["", "s"][r.below(2)], text(r, 300)),
        },
        3 | 4 => PeerFeature::Mode {
            state_type: r.below(3) as u8,
            verify_tx: r.below(2) == 1,
            nipopow: [None, Some(1), Some(r.next() as i32)][r.below(3)],
            blocks_to_keep: [-1, -2, 0, 1440, r.next() as i32, i32::MIN, i32::MAX][r.below(7)],
        },
        // an id this client does not know, or one it does with bytes that are not that feature's
        _ => {
            let n = r.below(20);
            PeerFeature::Unknown {
                feature_id: [0, 1, 5, 15, 17, 200, 255][r.below(7)],
                data: r.bytes(n),
            }
        }
    }
}
fn some_handshake(r: &mut Rng) -> Handshake {
    let n = r.below(5);
    Handshake {
        time: r.number(),
        peer_spec: PeerSpec {
            agent_name: format!("a{}", text(r, 300)),
            version: Version {
                major: r.next() as u8,
                minor: r.next() as u8,
                patch: r.next() as u8,
            },
            node_name: text(r, 300),
            declared_address: match r.below(3) {
                0 => None,
                1 => Some(DeclaredAddress {
                    addr: r.bytes(4),
                    port: some_port(r),
                }),
                _ => Some(DeclaredAddress {
                    addr: r.bytes(16),
                    port: r.below(65536) as u32,
                }),
            },
            features: (0..n).map(|_| some_feature(r)).collect(),
        },
    }
}

// ---- whole numbers ----

#[test]
fn a_number_is_written_as_the_vendored_codec_writes_it() {
    let mut r = Rng(0x1234_5678_9ABC_DEF1);
    let mut edges: Vec<u64> = vec![0, 1, 127, 128, 16383, 16384, u32::MAX as u64, u64::MAX];
    edges.extend((0..64).flat_map(|b| [1u64 << b, (1u64 << b).wrapping_sub(1), (1u64 << b) + 1]));
    for v in edges.into_iter().chain((0..20_000).map(|_| r.number())) {
        let (mut ours, mut theirs) = (Writer::new(), VlqWriter::new());
        ours.put_u64(v);
        ours.put_u32(v as u32);
        ours.put_u16(v as u16);
        ours.put_i32(v as i32);
        ours.put_i64(v as i64);
        ours.put_u8(v as u8);
        theirs.put_u64(v);
        theirs.put_u32(v as u32);
        theirs.put_u16(v as u16);
        theirs.put_i32(v as i32);
        theirs.put_i64(v as i64);
        theirs.put_u8(v as u8);
        assert_eq!(ours.result(), theirs.result(), "{v}");
    }
    // a negative number whose ZigZag form has its top bit set is ten bytes, as the reference node writes it
    let mut w = Writer::new();
    w.put_i32(i32::MIN);
    assert_eq!(w.result().len(), 10);
}

#[test]
fn a_number_is_read_as_the_vendored_codec_reads_it_and_refused_where_it_refuses() {
    let mut r = Rng(0xDEAD_BEEF_0BAD_F00D);
    for round in 0..60_000 {
        // bytes at random; or a number as written, perhaps damaged; or a run of bytes that all say "more follows"
        let bytes = match r.below(4) {
            0 => {
                let n = r.below(14);
                r.bytes(n)
            }
            1 => vec![0x80 | r.next() as u8; r.below(13)],
            _ => {
                let mut w = VlqWriter::new();
                w.put_u64(r.number());
                let good = w.result();
                if r.below(2) == 0 {
                    good
                } else {
                    r.damaged(&good)
                }
            }
        };
        macro_rules! same {
            ($read:ident) => {{
                let (mut ours, mut theirs) = (Reader::new(&bytes), VlqReader::new(&bytes));
                let (a, b) = (ours.$read(), theirs.$read());
                assert_eq!(
                    a.ok(),
                    b.ok(),
                    "round {round}, {}: {bytes:02x?}",
                    stringify!($read)
                );
                assert_eq!(
                    ours.position(),
                    theirs.position(),
                    "round {round}, {}: how much was read of {bytes:02x?}",
                    stringify!($read)
                );
                assert_eq!(ours.remaining(), theirs.remaining());
            }};
        }
        same!(get_u64);
        same!(get_u16);
        same!(get_u32_exact);
        same!(get_i32);
        same!(get_i64);
        same!(get_u8);
        let n = r.below(20);
        let (mut ours, mut theirs) = (Reader::new(&bytes), VlqReader::new(&bytes));
        assert_eq!(
            ours.get_bytes(n).ok(),
            theirs.get_bytes(n).ok(),
            "round {round}"
        );
        assert_eq!(ours.position(), theirs.position());
    }
    // a length no slice could have is refused, not added to a position and wrapped round
    assert!(Reader::new(&[1, 2, 3]).get_bytes(usize::MAX).is_err());
}

// ---- frames ----

#[test]
fn a_frame_is_the_same_bytes_and_reads_back_the_same_from_either() {
    let mut r = Rng(0x0F0F_F0F0_1357_9BDF);
    for round in 0..4_000 {
        let magic = [
            r.next() as u8,
            r.next() as u8,
            r.next() as u8,
            r.next() as u8,
        ];
        let n = [0, 1, 32, 300, r.below(5000)][r.below(5)];
        let frame = MessageFrame {
            code: r.next() as u8,
            payload: r.bytes(n),
        };
        let bytes = serialize_frame(&magic, &frame);
        let theirs = vf::serialize_frame(
            &magic,
            &vf::MessageFrame {
                code: frame.code,
                payload: frame.payload.clone(),
            },
        );
        assert_eq!(bytes, theirs, "round {round}");
        assert_eq!(
            deserialize_frame(&magic, &bytes),
            Ok(Some((frame.clone(), bytes.len())))
        );
        // with more after it, only the frame is taken; with any of it missing, there is no frame yet
        let mut two = bytes.clone();
        two.extend(serialize_frame(&magic, &frame));
        assert_eq!(
            deserialize_frame(&magic, &two),
            Ok(Some((frame.clone(), bytes.len())))
        );
        let cut = r.below(bytes.len());
        assert_eq!(
            deserialize_frame(&magic, &bytes[..cut]),
            Ok(None),
            "round {round}: cut at {cut}"
        );
        // damaged, or read on another network: the two agree on what it is
        let other = [magic[0] ^ 1, magic[1], magic[2], magic[3]];
        for (m, data) in [
            (magic, r.damaged(&bytes)),
            (other, bytes.clone()),
            (magic, r.bytes(n.min(40))),
        ] {
            let ours = deserialize_frame(&m, &data);
            let theirs = vf::deserialize_frame(&m, &data);
            // a length above the largest message is refused here at once; the vendored codec's connection refuses it
            // (`PayloadTooLarge`), and its frame reader alone would wait for the bytes
            if data.len() >= 9
                && i32::from_be_bytes([data[5], data[6], data[7], data[8]]) as i64
                    > MAX_PAYLOAD_SIZE as i64
                && data[..4] == m
            {
                assert!(ours.is_err(), "round {round}");
                continue;
            }
            match (ours, theirs) {
                (Ok(None), Ok(None)) | (Err(_), Err(_)) => {}
                (Ok(Some((f, used))), Ok(Some((g, theirs_used)))) => {
                    assert_eq!(
                        (f.code, f.payload, used),
                        (g.code, g.payload, theirs_used),
                        "round {round}"
                    )
                }
                (a, b) => panic!(
                    "round {round}: {data:02x?} read here as {a:?} and there as {:?}",
                    b.map(|x| x.map(|y| y.1))
                ),
            }
        }
    }
    assert!(
        deserialize_frame(&MAINNET_MAGIC, &[1, 0, 2, 4, 55, 0x7F, 0xFF, 0xFF, 0xFF]).is_err(),
        "a length no message has"
    );
    assert!(
        deserialize_frame(&MAINNET_MAGIC, &[1, 0, 2, 4, 55, 0xFF, 0xFF, 0xFF, 0xFF]).is_err(),
        "a negative length"
    );
    assert_eq!(MAINNET_MAGIC, vf::MAINNET_MAGIC);
}

// ---- the handshake ----

/// The declared address of a handshake is read otherwise by the reference node than by the vendored codec (finding
/// 80), so before these bytes are given to the copy: any byte but nought says "an address follows" to the reference
/// where only 1 does to the copy, so such a byte is made 1 for the copy (the first thing answered is the bytes so
/// changed); and the reference fails on an address that is not four bytes or sixteen, and on a port over 65535, which
/// the copy reads (the second thing answered is whether these bytes are such: then the wallet must refuse them, and
/// there is nothing in the copy to hold it to).
fn declared_address_for_the_copy(data: &[u8]) -> (Vec<u8>, bool) {
    let mut r = Reader::new(data);
    let mut marker = || -> Result<u8, Malformed> {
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

/// A feature read by both. Alike, but in three cases, where the wallet is held to the reference node (finding 80):
/// bytes that are a feature's and not exactly as it is written (something after its end, a number written long, a
/// byte for yes that is not 1), which the reference reads as the feature and the copy keeps as they came; a local
/// address whose port is over 65535; and a mode whose state is neither 0 nor 1 (`StateType.fromCode`). The last two
/// the reference drops and the copy reads.
fn feature_read_alike(round: usize, data: &[u8], ours: &PeerFeature, theirs: &vh::PeerFeature) {
    if *ours == feature(theirs) {
        return;
    }
    match (ours, theirs) {
        (
            PeerFeature::Unknown { feature_id: 2, .. },
            vh::PeerFeature::LocalAddress { port, .. },
        ) if *port > 65535 => {}
        (PeerFeature::Unknown { feature_id: 16, .. }, vh::PeerFeature::Mode { state_type, .. })
            if *state_type > 1 => {}
        (
            typed,
            vh::PeerFeature::Unknown {
                feature_id,
                data: body,
            },
        ) if !matches!(typed, PeerFeature::Unknown { .. }) => {
            // written out as that feature is written, it is other bytes than came, and the copy reads those as the
            // same feature: so the two differ on these bytes only in that they are not exactly the feature's own
            let exact = vh::serialize_handshake(&vh::Handshake {
                time: 0,
                peer_spec: vh::PeerSpec {
                    agent_name: "a".into(),
                    version: vh::Version {
                        major: 1,
                        minor: 2,
                        patch: 3,
                    },
                    node_name: String::new(),
                    declared_address: None,
                    features: vec![their_feature(typed)],
                },
            });
            let again = vh::deserialize_handshake(&exact).unwrap();
            assert_eq!(
                feature(&again.peer_spec.features[0]),
                *typed,
                "round {round}: {data:02x?}"
            );
            // (a handshake ends with its last feature's bytes: written exactly, these are not the bytes that came)
            assert!(!exact.ends_with(body), "round {round}: {data:02x?}");
            assert!([2, 3, 4, 16].contains(feature_id));
        }
        _ => panic!("round {round}: {data:02x?} holds {ours:?} here and {theirs:?} there"),
    }
}

#[test]
fn a_handshake_is_the_same_bytes_and_reads_back_the_same_from_either() {
    let mut r = Rng(0xA5A5_5A5A_C3C3_3C3C);
    let (mut alike, mut apart) = (0, 0);
    for round in 0..20_000 {
        let hs = some_handshake(&mut r);
        let bytes = serialize_handshake(&hs);
        assert_eq!(
            bytes,
            vh::serialize_handshake(&their_handshake(&hs)),
            "round {round}: {hs:?}"
        );
        // what is read back, by either, from the bytes as written and from those bytes damaged
        for data in [bytes.clone(), r.damaged(&bytes), r.damaged(&bytes), {
            let n = r.below(60);
            r.bytes(n)
        }] {
            let ours = deserialize_handshake_with_consumed(&data);
            let (for_copy, refused_by_the_reference) = declared_address_for_the_copy(&data);
            if refused_by_the_reference {
                assert!(ours.is_err(), "round {round}: {data:02x?}");
                apart += 1;
                continue;
            }
            let theirs = vh::deserialize_handshake_with_consumed(&for_copy);
            match (ours, theirs) {
                (Err(_), Err(_)) => {}
                (Ok((a, used)), Ok((b, theirs_used))) => {
                    let (mut ours_rest, mut theirs_rest) = (a.clone(), handshake(&b));
                    ours_rest.peer_spec.features.clear();
                    theirs_rest.peer_spec.features.clear();
                    assert_eq!(ours_rest, theirs_rest, "round {round}: {data:02x?}");
                    assert_eq!(
                        a.peer_spec.features.len(),
                        b.peer_spec.features.len(),
                        "round {round}: {data:02x?}"
                    );
                    for (x, y) in a.peer_spec.features.iter().zip(&b.peer_spec.features) {
                        feature_read_alike(round, &data, x, y);
                    }
                    assert_eq!(
                        used, theirs_used,
                        "round {round}: how much of {data:02x?} is the handshake"
                    );
                    assert_eq!(deserialize_handshake(&data), Ok(a));
                    alike += 1;
                }
                (a, b) => {
                    panic!("round {round}: {data:02x?} read here as {a:?} and there as {b:?}")
                }
            }
        }
    }
    // both were met: handshakes read alike by the two, and declared addresses only the reference refuses
    assert!(
        alike > 10_000 && apart > 100,
        "{alike} read alike, {apart} set apart"
    );
    // larger than any handshake: refused whole, whatever it holds
    assert!(deserialize_handshake_with_consumed(&vec![1u8; MAX_HANDSHAKE_SIZE + 1]).is_err());
    assert_eq!(MAX_HANDSHAKE_SIZE, vh::MAX_HANDSHAKE_SIZE);
}

/// The bytes here are worked by hand from the reference node's source (ergoplatform/ergo v6.0.10 and scorex-util's
/// VLQ reader and writer), not taken from either codec. What a rule rests on is named beside it. Two things here are
/// the JVM's and not in that source: an address is made of four bytes or sixteen and no other number
/// (`InetAddress.getByAddress`), and a port is at most 65535 (`InetSocketAddress`).
#[test]
fn what_the_reference_node_writes_and_reads_is_written_and_read_so() {
    let spec = |declared_address: Option<DeclaredAddress>, features: Vec<PeerFeature>| Handshake {
        time: 0,
        peer_spec: PeerSpec {
            agent_name: "a".into(),
            version: Version {
                major: 1,
                minor: 2,
                patch: 3,
            },
            node_name: "n".into(),
            declared_address,
            features,
        },
    };
    // the time, "a", 1.2.3, "n"
    let front = [0, 1, b'a', 1, 2, 3, 1, b'n'];
    // then no address, one feature: its id, its length, its bytes
    let with_feature = |id: u8, body: &[u8]| {
        let mut w = Writer::new();
        w.put_bytes(&front);
        w.put_bytes(&[0, 1, id]);
        w.put_u16(body.len() as u16);
        w.put_bytes(body);
        w.result()
    };
    let feature_of = |id: u8, body: &[u8]| {
        deserialize_handshake(&with_feature(id, body))
            .unwrap()
            .peer_spec
            .features
            .remove(0)
    };
    let kept = |id: u8, body: &[u8]| PeerFeature::Unknown {
        feature_id: id,
        data: body.to_vec(),
    };

    // ---- the session: the network's four bytes and a `Long` (`putLong`: ZigZag, then VLQ)
    let session = |session_id: i64| PeerFeature::SessionId {
        magic: MAINNET_MAGIC,
        session_id,
    };
    for (id, written) in [
        (-42, vec![0x53]),
        (1, vec![0x02]),
        (0, vec![0x00]),
        (i64::MAX, [vec![0xFE], vec![0xFF; 8], vec![0x01]].concat()),
        (i64::MIN, [vec![0xFF; 9], vec![0x01]].concat()),
    ] {
        let body = [&MAINNET_MAGIC[..], &written].concat();
        assert_eq!(
            serialize_handshake(&spec(None, vec![session(id)])),
            with_feature(3, &body),
            "{id}"
        );
        assert_eq!(feature_of(3, &body), session(id), "{id}");
    }
    // what follows a feature's last field is not looked at (`PeerSpec.scala` gives each feature its bytes, and no
    // `parse` asks whether any are left)
    let longer = [&MAINNET_MAGIC[..], &[0x53, 0x00]].concat();
    assert_eq!(feature_of(3, &longer), session(-42));
    // eight bytes as they stand, which this wallet wrote until finding 79, are read from their front: a clock in
    // nanoseconds begins 0x18 until the end of January 2027, a whole number in itself, 24, which is 12
    let clock = [&MAINNET_MAGIC[..], &0x18F6_2D90_8A4E_0000i64.to_be_bytes()].concat();
    assert_eq!(feature_of(3, &clock), session(12));
    // and where no number can be read (each of the eight says another follows), there is no session: the reference
    // drops such a feature, and here it is kept as it came
    let no_number = [&MAINNET_MAGIC[..], &(-42i64).to_be_bytes()].concat();
    assert_eq!(feature_of(3, &no_number), kept(3, &no_number));

    // ---- the mode: a state, a byte for "verifies transactions", perhaps a NiPoPoW number, the blocks kept
    let mode = |state_type, verify_tx, nipopow, blocks_to_keep| PeerFeature::Mode {
        state_type,
        verify_tx,
        nipopow,
        blocks_to_keep,
    };
    // the light wallet's own, and a node's that keeps everything (-1 is 1 in ZigZag)
    for (m, written) in [
        (mode(1, false, Some(1), 0), vec![1, 0, 1, 2, 0]),
        (mode(0, true, None, -1), vec![0, 1, 0, 1]),
    ] {
        assert_eq!(
            serialize_handshake(&spec(None, vec![m.clone()])),
            with_feature(16, &written)
        );
        assert_eq!(feature_of(16, &written), m);
    }
    // a field a later node adds after these is passed over (`ModePeerFeature.scala`: "it allows additional
    // information to be stored there"), up to 511 bytes in all; 512 are no mode
    assert_eq!(
        feature_of(16, &[1, 0, 1, 2, 0, 7]),
        mode(1, false, Some(1), 0)
    );
    let padded = |n: usize| [vec![1, 0, 1, 2, 0], vec![7u8; n - 5]].concat();
    assert_eq!(feature_of(16, &padded(511)), mode(1, false, Some(1), 0));
    assert_eq!(feature_of(16, &padded(512)), kept(16, &padded(512)));
    // cut short, or of a state that is neither 0 nor 1 (`StateType.fromCode`): no mode
    assert_eq!(feature_of(16, &[1, 0, 1]), kept(16, &[1, 0, 1]));
    assert_eq!(feature_of(16, &[2, 0, 0, 0]), kept(16, &[2, 0, 0, 0]));
    // "verifies" is a byte above nought as a signed byte (`byteToBoolean`): 0x7f yes, 0x80 no
    assert_eq!(feature_of(16, &[0, 0x7F, 0, 1]), mode(0, true, None, -1));
    assert_eq!(feature_of(16, &[0, 0x80, 0, 1]), mode(0, false, None, -1));
    // and any byte but nought says a NiPoPoW number follows (`getOption`)
    assert_eq!(feature_of(16, &[1, 0, 2, 2, 0]), mode(1, false, Some(1), 0));

    // ---- a local address: four bytes and a port (9030 is c6 46)
    let local = |port| PeerFeature::LocalAddress {
        addr: [127, 0, 0, 1],
        port,
    };
    assert_eq!(
        serialize_handshake(&spec(None, vec![local(9030)])),
        with_feature(2, &[127, 0, 0, 1, 0xC6, 0x46])
    );
    assert_eq!(feature_of(2, &[127, 0, 0, 1, 0xC6, 0x46]), local(9030));
    assert_eq!(
        feature_of(2, &[127, 0, 0, 1, 0xFF, 0xFF, 0x03]),
        local(65535)
    );
    // a port over 65535 is no port, and the feature is dropped
    let over = [127, 0, 0, 1, 0x80, 0x80, 0x04];
    assert_eq!(feature_of(2, &over), kept(2, &over));

    // ---- the declared address: a byte that says one follows, its length and four, its bytes, its port
    let declared = |bytes: &[u8]| deserialize_handshake(&[&front[..], bytes].concat());
    let at = |addr: &[u8]| {
        Some(DeclaredAddress {
            addr: addr.to_vec(),
            port: 9030,
        })
    };
    let four = [1, 8, 127, 0, 0, 1, 0xC6, 0x46, 0];
    assert_eq!(
        serialize_handshake(&spec(at(&[127, 0, 0, 1]), vec![])),
        [&front[..], &four].concat()
    );
    assert_eq!(declared(&four), Ok(spec(at(&[127, 0, 0, 1]), vec![])));
    let sixteen = [&[1u8, 20][..], &[9u8; 16], &[0xC6, 0x46, 0]].concat();
    assert_eq!(declared(&sixteen), Ok(spec(at(&[9; 16]), vec![])));
    // any byte but nought says an address follows (`getOption`)
    assert_eq!(
        declared(&[2, 8, 127, 0, 0, 1, 0xC6, 0x46, 0]),
        Ok(spec(at(&[127, 0, 0, 1]), vec![]))
    );
    // a length under four is less than no bytes (`getBytes(fas - 4)`); four is no bytes, and five is one more than
    // an address has; a port of 65536: each fails the handshake
    assert!(declared(&[1, 3, 0, 0, 0, 0, 0]).is_err());
    assert!(declared(&[1, 4, 0xC6, 0x46, 0]).is_err());
    assert!(declared(&[1, 9, 127, 0, 0, 1, 1, 0xC6, 0x46, 0]).is_err());
    assert!(declared(&[1, 8, 127, 0, 0, 1, 0x80, 0x80, 0x04, 0]).is_err());

    // ---- a number: ten bytes at most, and the tenth gives one bit (`getULong`)
    let ten = [vec![0xFF; 9], vec![0x7F]].concat();
    assert_eq!(Reader::new(&ten).get_u64(), Ok(u64::MAX));
    assert!(Reader::new(&[0xFF; 11]).get_u64().is_err());
    assert!(Reader::new(&[0xFF; 10]).get_u64().is_err());
    // an unsigned short (`getUShort`): 2^32 + 5 has 5 in its low 32 bits, and is read as 5; 65536 is refused
    let mut w = Writer::new();
    w.put_u64((1 << 32) + 5);
    assert_eq!(Reader::new(&w.result()).get_u16(), Ok(5));
    let mut w = Writer::new();
    w.put_u64(65_536);
    assert!(Reader::new(&w.result()).get_u16().is_err());

    // ---- sync info (`ErgoSyncInfoSerializer`)
    let none = Ok(SyncInfo::V1 { header_ids: vec![] });
    // no ids; no ids and one byte more, whatever it is: the older form with none. Two bytes more: the newer form
    assert_eq!(deserialize_sync_info(&[0]), none);
    assert_eq!(deserialize_sync_info(&[0, 0]), none);
    assert_eq!(deserialize_sync_info(&[0, 0xFF]), none);
    assert_eq!(
        deserialize_sync_info(&[0, 0xFF, 0]),
        Ok(SyncInfo::V2 { headers: vec![] })
    );
    assert!(deserialize_sync_info(&[0, 0, 0]).is_err());
    // a header of 999 bytes is written and read back; one of 1000 is neither
    let of = |len: usize| SyncInfo::V2 {
        headers: vec![vec![7u8; len]],
    };
    let written = serialize_sync_info(&of(999)).unwrap();
    assert_eq!(deserialize_sync_info(&written), Ok(of(999)));
    assert!(serialize_sync_info(&of(1000)).is_err());
    // (the same message, its header's length raised by one and a byte added: 999 is e7 07, 1000 is e8 07)
    let mut one_more = written.clone();
    assert_eq!(one_more[3..5], [0xE7, 0x07]);
    one_more[3] = 0xE8;
    one_more.push(7);
    assert!(deserialize_sync_info(&one_more).is_err());

    // ---- modifiers: none is read, as none (`ModifiersSpec.parse`), and of any kind (`NetworkObjectTypeId.fromByte`)
    for kind in [101, 2, 77] {
        assert_eq!(
            deserialize_modifiers(&[kind, 0]),
            Ok(ModifiersData {
                type_id: kind,
                modifiers: vec![]
            })
        );
    }
}

#[test]
fn the_handshake_this_wallet_sends_is_read_by_the_vendored_codec_as_what_it_says() {
    // what `our_handshake` sends for a light client: its mode, and the session it is
    let hs = Handshake {
        time: 1_763_000_000_000,
        peer_spec: PeerSpec {
            agent_name: tachys_net::AGENT.into(),
            version: tachys_net::PROTOCOL,
            node_name: tachys_net::AGENT.into(),
            declared_address: None,
            features: vec![
                PeerFeature::Mode {
                    state_type: 1,
                    verify_tx: false,
                    nipopow: Some(1),
                    blocks_to_keep: 0,
                },
                PeerFeature::SessionId {
                    magic: MAINNET_MAGIC,
                    session_id: -42,
                },
            ],
        },
    };
    let read = vh::deserialize_handshake(&serialize_handshake(&hs)).unwrap();
    assert_eq!(read.peer_spec.agent_name, "tachys");
    assert_eq!(
        read.peer_spec.version.to_string(),
        tachys_net::PROTOCOL.to_string()
    );
    assert_eq!(read.peer_spec.features.len(), 2);
    assert!(matches!(
        read.peer_spec.features[0],
        vh::PeerFeature::Mode {
            state_type: 1,
            verify_tx: false,
            nipopow: Some(1),
            blocks_to_keep: 0
        }
    ));
    assert!(matches!(
        read.peer_spec.features[1],
        vh::PeerFeature::SessionId {
            magic: [1, 0, 2, 4],
            session_id: -42
        }
    ));
}

// ---- messages ----

/// One message, written and read by both: `ours` and `theirs` each give what they read of `data`, as this codec's value.
fn read_alike<T: PartialEq + std::fmt::Debug>(
    what: &str,
    round: usize,
    data: &[u8],
    ours: Option<T>,
    theirs: Option<T>,
) {
    assert_eq!(ours, theirs, "round {round}: {what} {data:02x?}");
}

/// The kinds of thing the vendored codec knows. The reference node takes any byte for the kind
/// (`NetworkObjectTypeId.fromByte`), and so does the wallet.
fn known_kind(kind: u8) -> bool {
    [101, 102, 104, 108, 2].contains(&kind)
}

/// A modifiers message read by both: alike, but where the reference node is known to read otherwise than the vendored
/// codec, and there the wallet is held to the reference. A kind the copy does not know it refuses, whatever follows:
/// the wallet must read such a message exactly as it reads the same bytes under a kind the copy knows. A message of
/// none the copy refuses: the wallet reads it, as none (`ModifiersSpec.parse`).
fn modifiers_read_alike(round: usize, data: &[u8]) {
    let ours = deserialize_modifiers(data).ok();
    let mut as_headers = data.to_vec();
    if let Some(kind) = as_headers.first_mut().filter(|k| !known_kind(**k)) {
        assert!(
            vm::deserialize_modifiers(data).is_err(),
            "round {round}: modifiers {data:02x?}"
        );
        *kind = 101;
        let same = deserialize_modifiers(&as_headers).ok();
        assert_eq!(
            ours.as_ref().map(|m| &m.modifiers),
            same.as_ref().map(|m| &m.modifiers),
            "round {round}: modifiers {data:02x?}"
        );
        assert!(ours.as_ref().is_none_or(|m| m.type_id == data[0]));
    }
    let ours = deserialize_modifiers(&as_headers).ok();
    let theirs = vm::deserialize_modifiers(&as_headers)
        .ok()
        .map(|d| ModifiersData {
            type_id: d.type_id,
            modifiers: d.modifiers,
        });
    if ours.as_ref().is_some_and(|m| m.modifiers.is_empty()) {
        assert_eq!(theirs, None, "round {round}: modifiers {data:02x?}");
        return;
    }
    read_alike("modifiers", round, &as_headers, ours, theirs);
}

#[test]
fn each_message_is_the_same_bytes_and_reads_back_the_same_from_either() {
    let mut r = Rng(0x6A09_E667_F3BC_C908);
    assert_eq!(
        (
            CODE_REQUEST_MODIFIER,
            CODE_MODIFIER,
            CODE_INV,
            CODE_SYNC_INFO,
            CODE_GET_NIPOPOW_PROOF,
            CODE_NIPOPOW_PROOF
        ),
        (
            vm::CODE_REQUEST_MODIFIER,
            vm::CODE_MODIFIER,
            vm::CODE_INV,
            vm::CODE_SYNC_INFO,
            vm::CODE_GET_NIPOPOW_PROOF,
            vm::CODE_NIPOPOW_PROOF
        )
    );
    for round in 0..6_000 {
        let random = {
            let n = r.below(80);
            r.bytes(n)
        };

        // inventory: none, some, the most there may be, and one more than that
        let n = [0, 1, 3, 400, 401, r.below(30)][r.below(6)];
        let inv = InvData {
            type_id: r.next() as u8,
            ids: (0..n).map(|_| r.id()).collect(),
        };
        let ours = serialize_inv(&inv);
        let theirs = vm::serialize_inv(&vt::InvData {
            type_id: inv.type_id,
            ids: inv.ids.clone(),
        });
        assert_eq!(
            ours.clone().ok(),
            theirs.ok(),
            "round {round}: an inventory of {n}"
        );
        for data in [
            ours.clone().unwrap_or_default(),
            r.damaged(&ours.unwrap_or_default()),
            random.clone(),
        ] {
            read_alike(
                "inv",
                round,
                &data,
                deserialize_inv(&data).ok(),
                vm::deserialize_inv(&data).ok().map(|d| InvData {
                    type_id: d.type_id,
                    ids: d.ids,
                }),
            );
        }

        // modifiers
        let n = [0, 1, 2, r.below(12)][r.below(4)];
        // of a kind the vendored codec knows, most of them; it refuses any other, where the reference node takes any
        // byte for the kind (`NetworkObjectTypeId.fromByte`), as the wallet's codec does
        let mods = ModifiersData {
            type_id: [101, 102, 104, 108, 2, r.next() as u8][r.below(6)],
            modifiers: (0..n)
                .map(|_| {
                    let len = [0, 1, 220, r.below(600)][r.below(4)];
                    (r.id(), r.bytes(len))
                })
                .collect(),
        };
        let ours = serialize_modifiers(&mods);
        let theirs = vm::serialize_modifiers(&vt::ModifiersData {
            type_id: mods.type_id,
            modifiers: mods.modifiers.clone(),
        });
        if known_kind(mods.type_id) {
            assert_eq!(
                ours.clone().ok(),
                theirs.ok(),
                "round {round}: {n} modifiers"
            );
        } else {
            assert!(
                theirs.is_err(),
                "round {round}: kind {} written by the vendored codec",
                mods.type_id
            );
        }
        for data in [
            ours.clone().unwrap_or_default(),
            r.damaged(&ours.unwrap_or_default()),
            random.clone(),
        ] {
            modifiers_read_alike(round, &data);
        }

        // sync info, both forms, at and over each form's limits
        let info = if r.below(2) == 0 {
            let n = [0, 1, 10, 1001, 1002][r.below(5)];
            SyncInfo::V1 {
                header_ids: (0..n).map(|_| r.id()).collect(),
            }
        } else {
            let n = [0, 1, 4, 50, 51][r.below(5)];
            // (one header too long in a few of them only: with one in most, a message of fifty was never written)
            let long = if r.below(6) == 0 {
                r.below(n.max(1))
            } else {
                usize::MAX
            };
            SyncInfo::V2 {
                headers: (0..n)
                    .map(|i| {
                        let len = if i == long {
                            1000
                        } else {
                            [0, 1, 220, 999][r.below(4)]
                        };
                        r.bytes(len)
                    })
                    .collect(),
            }
        };
        let ours = serialize_sync_info(&info);
        assert_eq!(
            ours.clone().ok(),
            vm::serialize_sync_info(&their_sync(&info)).ok(),
            "round {round}: {info:?}"
        );
        for data in [
            ours.clone().unwrap_or_default(),
            r.damaged(&ours.unwrap_or_default()),
            random.clone(),
        ] {
            // no ids and one byte more: the older form with none to the reference node, whatever the byte, where the
            // copy takes any byte after the nought for the start of the newer form (finding 80)
            let mut front = Reader::new(&data);
            if front.get_u16() == Ok(0) && front.remaining() == 1 {
                assert_eq!(
                    deserialize_sync_info(&data),
                    Ok(SyncInfo::V1 { header_ids: vec![] }),
                    "round {round}: sync info {data:02x?}"
                );
                continue;
            }
            read_alike(
                "sync info",
                round,
                &data,
                deserialize_sync_info(&data).ok(),
                vm::deserialize_sync_info(&data).ok().map(|s| sync(&s)),
            );
        }

        // the request for a proof, and the proof
        let ask = NipopowProofData {
            m: [6, 0, -1, r.next() as i32][r.below(4)],
            k: [10, r.next() as i32][r.below(2)],
            header_id_opt: if r.below(2) == 0 { None } else { Some(r.id()) },
        };
        let ours = serialize_get_nipopow_proof(&ask);
        assert_eq!(
            ours,
            vm::serialize_get_nipopow_proof(&vt::NipopowProofData {
                m: ask.m,
                k: ask.k,
                header_id_opt: ask.header_id_opt
            }),
            "round {round}"
        );
        for data in [ours.clone(), r.damaged(&ours), random.clone()] {
            read_alike(
                "proof request",
                round,
                &data,
                deserialize_get_nipopow_proof(&data).ok(),
                vm::deserialize_get_nipopow_proof(&data)
                    .ok()
                    .map(|d| NipopowProofData {
                        m: d.m,
                        k: d.k,
                        header_id_opt: d.header_id_opt,
                    }),
            );
        }
        let proof = {
            let n = [0, 1, 700, r.below(3000)][r.below(4)];
            r.bytes(n)
        };
        let ours = serialize_nipopow_proof(&proof);
        assert_eq!(
            ours.clone().ok(),
            vm::serialize_nipopow_proof(&proof).ok(),
            "round {round}"
        );
        for data in [
            ours.clone().unwrap_or_default(),
            r.damaged(&ours.unwrap_or_default()),
            random.clone(),
        ] {
            read_alike(
                "proof",
                round,
                &data,
                deserialize_nipopow_proof(&data).ok(),
                vm::deserialize_nipopow_proof(&data).ok(),
            );
        }
    }
}

#[test]
fn a_count_a_peer_gives_makes_room_for_no_more_than_the_bytes_it_sent() {
    // the most ids an inventory may claim, and the most modifiers 31 bits can say, with none of them sent
    let mut w = Writer::new();
    w.put_u8(101);
    w.put_u32(400);
    assert!(deserialize_inv(&w.result()).is_err());
    let mut w = Writer::new();
    w.put_u8(101);
    w.put_u32(i32::MAX as u32);
    assert!(deserialize_modifiers(&w.result()).is_err());
    // a modifier said to be as long as 31 bits can say, with a few bytes behind it
    let mut w = Writer::new();
    w.put_u8(101);
    w.put_u32(1);
    w.put_bytes(&[7; 32]);
    w.put_u32(i32::MAX as u32);
    w.put_bytes(&[1, 2, 3]);
    assert!(deserialize_modifiers(&w.result()).is_err());
    // the most a modifiers message may hold, to the byte. The reference node counts, on reading, five bytes and for
    // each modifier its id and its bytes (`ModifiersSpec.parse`); the copy counts the four of the length as well, so
    // it refuses the last four bytes the reference takes. One byte more than the reference takes, both refuse
    let most = 2_048_576 * 4 - 5 - 32;
    for (len, taken, by_the_copy) in [
        (most - 4, true, true),
        (most - 3, true, false),
        (most, true, false),
        (most + 1, false, false),
    ] {
        let mut w = Writer::new();
        w.put_u8(101);
        w.put_u32(1);
        w.put_bytes(&[7; 32]);
        w.put_u32(len as u32);
        w.put_bytes(&vec![9u8; len]);
        let data = w.result();
        assert_eq!(deserialize_modifiers(&data).is_ok(), taken, "{len}");
        assert_eq!(
            vm::deserialize_modifiers(&data).is_ok(),
            by_the_copy,
            "{len}, by the vendored codec"
        );
    }
    // one more than there may be, all of them sent: what the round above cannot make, since neither writer will
    // write it. 401 ids, 51 headers: refused by both; the most there may be, taken by both
    for (n, taken) in [(400usize, true), (401, false)] {
        let mut w = Writer::new();
        w.put_u8(101);
        w.put_u32(n as u32);
        w.put_bytes(&vec![5u8; 32 * n]);
        let data = w.result();
        assert_eq!(deserialize_inv(&data).is_ok(), taken, "{n} ids");
        assert_eq!(
            vm::deserialize_inv(&data).is_ok(),
            taken,
            "{n} ids, vendored"
        );
    }
    let mut w = Writer::new();
    w.put_u8(101);
    w.put_u32(0);
    let data = w.result();
    // no modifiers: read as none by the reference node and here; refused by the copy
    assert_eq!(
        deserialize_modifiers(&data),
        Ok(ModifiersData {
            type_id: 101,
            modifiers: vec![]
        })
    );
    assert!(vm::deserialize_modifiers(&data).is_err());
    for (n, taken) in [(50usize, true), (51, false)] {
        let mut w = Writer::new();
        w.put_u16(0);
        w.put_u8(0xFF);
        w.put_u8(n as u8);
        for _ in 0..n {
            w.put_u16(3);
            w.put_bytes(&[1, 2, 3]);
        }
        let data = w.result();
        assert_eq!(deserialize_sync_info(&data).is_ok(), taken, "{n} headers");
        assert_eq!(
            vm::deserialize_sync_info(&data).is_ok(),
            taken,
            "{n} headers, vendored"
        );
    }
    // a proof likewise
    let mut w = Writer::new();
    w.put_u32(1_900_000);
    w.put_bytes(&[1, 2, 3]);
    assert!(deserialize_nipopow_proof(&w.result()).is_err());
}

// ---- a connection, against the vendored one over a socket of this machine ----

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_cross_a_socket_between_this_connection_and_the_vendored_one_both_ways() {
    use tokio::io::AsyncWriteExt;
    let magic = [9, 8, 7, 6];
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let frames: Vec<(u8, Vec<u8>)> = vec![
        (55, vec![1, 2, 3]),
        (1, vec![]),
        (33, (0..200_000u32).map(|i| i as u8).collect()),
        (65, vec![0xFF; 70_000]),
        (22, vec![4]),
    ];
    let sent = frames.clone();
    // the vendored side: sends them all, then reads them all back
    let theirs = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut conn = ergo_p2p::connection::Connection::new(stream, magic);
        for (code, payload) in &sent {
            conn.send(*code, payload.clone()).await.unwrap();
        }
        let mut back = vec![];
        for _ in 0..sent.len() {
            let f = conn.read_message().await.unwrap();
            back.push((f.code, f.payload));
        }
        back
    });
    let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut ours = Connection::new_with_buffer(stream, magic, Vec::new());
    let mut got = vec![];
    for _ in 0..frames.len() {
        let f = tokio::time::timeout(std::time::Duration::from_secs(20), ours.read_message())
            .await
            .unwrap()
            .unwrap();
        got.push((f.code, f.payload));
    }
    assert_eq!(
        got, frames,
        "what the vendored connection sent, as this one read it"
    );
    for (code, payload) in &frames {
        ours.send(*code, payload.clone()).await.unwrap();
    }
    assert_eq!(
        theirs.await.unwrap(),
        frames,
        "and what this one sent, as the vendored one read it"
    );

    // a frame that arrives a few bytes at a time, after bytes already in hand from the handshake's read; then one
    // whose checksum is not its body's, which ends the connection's use; then the peer going away
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let first = serialize_frame(
        &magic,
        &MessageFrame {
            code: 55,
            payload: vec![5; 40],
        },
    );
    let second = serialize_frame(
        &magic,
        &MessageFrame {
            code: 33,
            payload: (0..5000u32).map(|i| (i * 7) as u8).collect(),
        },
    );
    let mut bad = serialize_frame(
        &magic,
        &MessageFrame {
            code: 65,
            payload: vec![6; 20],
        },
    );
    bad[10] ^= 1;
    let (in_hand, rest) = (
        first[..7].to_vec(),
        [&first[7..], &second[..], &bad[..]].concat(),
    );
    let peer = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        for piece in rest.chunks(13) {
            stream.write_all(piece).await.unwrap();
            stream.flush().await.unwrap();
        }
    });
    let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut ours = Connection::new_with_buffer(stream, magic, in_hand);
    let f = ours.read_message().await.unwrap();
    assert_eq!((f.code, f.payload), (55, vec![5; 40]));
    let f = ours.read_message().await.unwrap();
    assert_eq!((f.code, f.payload.len()), (33, 5000));
    assert!(matches!(
        ours.read_message().await,
        Err(ConnectionError::Frame(_))
    ));
    peer.await.unwrap();
    assert!(matches!(
        ours.read_message().await,
        Err(ConnectionError::Closed)
    ));
}
