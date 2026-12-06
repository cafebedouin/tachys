//! The rescue reveal rule. After a quantum-day flag, an owner proves a P2PK box is theirs by revealing a BIP32 node
//! `(k, c)` above the box's key and the path down to it; the verifier recomputes the key. Whoever can compute the
//! node can do this, and a quantum attacker can compute any node whose chain code they have seen (its key follows
//! from its public key). So the deepest safe node is the deepest one whose chain code never left the device.

use hmac::{Hmac, Mac};
use k256::elliptic_curve::sec1::ToEncodedPoint;
use k256::elliptic_curve::PrimeField;
use k256::{ProjectivePoint, Scalar};
use sha2::Sha512;

/// The bit that marks a hardened BIP32 index.
pub const HARDENED: u32 = 0x8000_0000;

/// A secp256k1 BIP32 node: private key and chain code.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node {
    pub key: [u8; 32],
    pub chain: [u8; 32],
}

/// What the wallet has shown outside the device, deepest-first in reach.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exported {
    /// Only addresses (box keys); no extended public key.
    Nothing,
    /// The EIP-3 change node `m/44'/429'/a'/0` (Nautilus, Satergo and the mobile wallet keep or show this one).
    Depth4,
    /// The account node `m/44'/429'/a'` (the Ledger app's shallowest export; tachys `wallet pubkey`).
    Depth3,
    /// The master key's extended public key.
    Master,
}

/// The depth of the deepest node a rescue may reveal (`m` is depth 0), or `None` when no BIP32 node is safe and
/// only a zero-knowledge proof of the seed or an enrollment made before the flag can work.
pub fn deepest_safe_reveal(e: Exported) -> Option<usize> {
    match e {
        Exported::Nothing => Some(4),
        Exported::Depth4 => Some(3),
        Exported::Depth3 => Some(2),
        Exported::Master => None,
    }
}

fn hmac512(key: &[u8], parts: &[&[u8]]) -> [u8; 64] {
    let mut m = <Hmac<Sha512> as Mac>::new_from_slice(key).expect("HMAC takes a key of any length");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

fn scalar(b: &[u8]) -> Option<Scalar> {
    let mut a = [0u8; 32];
    a.copy_from_slice(b);
    Option::from(Scalar::from_repr(a.into()))
}

/// The compressed public key of a private key.
pub fn public(key: &[u8; 32]) -> Option<[u8; 33]> {
    let s = scalar(key)?;
    let p = (ProjectivePoint::GENERATOR * s)
        .to_affine()
        .to_encoded_point(true);
    p.as_bytes().try_into().ok()
}

/// BIP32's master node from the 64-byte seed.
pub fn master(seed: &[u8]) -> Node {
    let i = hmac512(b"Bitcoin seed", &[seed]);
    Node {
        key: i[..32].try_into().unwrap(),
        chain: i[32..].try_into().unwrap(),
    }
}

/// BIP32's private child derivation, hardened or not. `None` in the 2^-127 case BIP32 skips.
pub fn child(n: &Node, i: u32) -> Option<Node> {
    let idx = i.to_be_bytes();
    let j = if i & HARDENED != 0 {
        hmac512(&n.chain, &[&[0u8], &n.key, &idx])
    } else {
        hmac512(&n.chain, &[&public(&n.key)?, &idx])
    };
    let k = scalar(&j[..32])? + scalar(&n.key)?;
    if bool::from(k.is_zero()) {
        return None;
    }
    Some(Node {
        key: k.to_bytes().into(),
        chain: j[32..].try_into().unwrap(),
    })
}

/// The node at `path` below `start`.
pub fn descend(start: &Node, path: &[u32]) -> Option<Node> {
    path.iter().try_fold(start.clone(), |n, &i| child(&n, i))
}

/// The verifier's check: from the revealed node, descend `rest` and compare with the box's key.
pub fn verify_reveal(revealed: &Node, rest: &[u32], box_key: &[u8; 33]) -> bool {
    descend(revealed, rest)
        .and_then(|n| public(&n.key))
        .as_ref()
        == Some(box_key)
}
