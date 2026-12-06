//! Rule B (`ergo-pq/v1`): `root = HMAC-SHA512("ergo-pq/v1", seed)`; a child is
//! `HMAC-SHA512(chain, 0x00 ‖ key ‖ be32(i + 2^31))` (SLIP-0010's hardened step, with no curve); leaves sit at
//! `429' / account' / scheme' / use' / index'`. A leaf is 32 bytes of key material; a scheme that needs more takes
//! `expand(leaf, label, n) = HMAC-SHA512(leaf, label)[..n]` for `1 <= n <= 64`.

use hmac::{Hmac, Mac};
use sha2::Sha512;

/// The HMAC key that makes the root: the domain string of rule B.
pub const ROOT_KEY: &[u8] = b"ergo-pq/v1";
/// SLIP-0044's coin type for Ergo: the first level under the root.
pub const COIN: u32 = 429;
/// Scheme numbers as posted: 1 the sign-once WOTS+ vault, 2 SLH-DSA-SHA2-128s, 3 the eight-key schedule.
pub const SCHEME_WOTS_VAULT: u32 = 1;
pub const SCHEME_SLH_DSA_128S: u32 = 2;
pub const SCHEME_SCHEDULE: u32 = 3;
/// `use` 0 is secret material, 1 public seed material (the per-vault seed a WOTS+ contract keys its hashes with).
pub const USE_SECRET: u32 = 0;
pub const USE_PUBLIC: u32 = 1;
const HARDENED: u32 = 0x8000_0000;

/// A node of the rule-B tree: 32 bytes of key and 32 bytes of chain code.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node {
    pub key: [u8; 32],
    pub chain: [u8; 32],
}

fn hmac512(key: &[u8], parts: &[&[u8]]) -> [u8; 64] {
    let mut m = <Hmac<Sha512> as Mac>::new_from_slice(key).expect("HMAC takes a key of any length");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

fn split(i: [u8; 64]) -> Node {
    let mut key = [0u8; 32];
    let mut chain = [0u8; 32];
    key.copy_from_slice(&i[..32]);
    chain.copy_from_slice(&i[32..]);
    Node { key, chain }
}

/// The root from the 64-byte BIP39 seed (the same seed the wallet's secp256k1 keys come from).
pub fn root(seed: &[u8]) -> Node {
    split(hmac512(ROOT_KEY, &[seed]))
}

/// The hardened child `i` (every level of rule B is hardened; `i` is the plain index, below 2^31).
pub fn child(n: &Node, i: u32) -> Node {
    assert!(
        i < HARDENED,
        "rule B indices are below 2^31; the hardened bit is added here"
    );
    split(hmac512(
        &n.chain,
        &[&[0u8], &n.key, &(i | HARDENED).to_be_bytes()],
    ))
}

/// The 32-byte leaf at `429' / account' / scheme' / use' / index'`.
pub fn leaf(seed: &[u8], account: u32, scheme: u32, use_: u32, index: u32) -> [u8; 32] {
    let mut n = root(seed);
    for i in [COIN, account, scheme, use_, index] {
        n = child(&n, i);
    }
    n.key
}

/// More key material from one leaf: `HMAC-SHA512(leaf, label)[..n]`, `1 <= n <= 64`. There is no counter form: a
/// counter appended to the label would change the first 64 bytes too, so it would be a different rule, not an
/// extension of this one.
pub fn expand(leaf: &[u8; 32], label: &str, n: usize) -> Result<Vec<u8>, String> {
    if !(1..=64).contains(&n) {
        return Err(format!("expand gives 1 to 64 bytes, not {n}"));
    }
    Ok(hmac512(leaf, &[label.as_bytes()])[..n].to_vec())
}
