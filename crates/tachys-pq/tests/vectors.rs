//! Rule B and the reveal rule against the posted vectors (`vectors/pq/derive-B.json`, BIP39 test mnemonic).

use serde_json::Value;
use tachys_pq::reveal::{self, Exported, HARDENED};
use tachys_pq::rule_b;

fn vectors() -> Value {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vectors/pq/derive-B.json"
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn seed(v: &Value) -> Vec<u8> {
    hex::decode(v["bip39_seed"].as_str().unwrap()).unwrap()
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap()
}

#[test]
fn the_root_is_the_posted_one() {
    let v = vectors();
    let r = rule_b::root(&seed(&v));
    assert_eq!(hex::encode(r.key), s(&v["root_b"], "key"));
    assert_eq!(hex::encode(r.chain), s(&v["root_b"], "chain"));
}

#[test]
fn the_vault_leaves_are_the_posted_ones() {
    let v = vectors();
    let sd = seed(&v);
    for (k, row) in v["wotsplus_vault"].as_array().unwrap().iter().enumerate() {
        let k = k as u32;
        let sec = rule_b::leaf(&sd, 0, rule_b::SCHEME_WOTS_VAULT, rule_b::USE_SECRET, k);
        let pub_seed = rule_b::leaf(&sd, 0, rule_b::SCHEME_WOTS_VAULT, rule_b::USE_PUBLIC, k);
        assert_eq!(hex::encode(sec), s(row, "secret"));
        assert_eq!(hex::encode(pub_seed), s(row, "seed"));
    }
}

#[test]
fn the_slh_dsa_seed_is_hmac_of_the_leaf_and_label_with_no_counter() {
    let v = vectors();
    let row = &v["slh_dsa_sha2_128s"][0];
    let l = rule_b::leaf(
        &seed(&v),
        0,
        rule_b::SCHEME_SLH_DSA_128S,
        rule_b::USE_SECRET,
        0,
    );
    assert_eq!(hex::encode(l), s(row, "leaf"));
    let seed48 = rule_b::expand(&l, "slh-dsa-sha2-128s", 48).unwrap();
    assert_eq!(hex::encode(&seed48), s(row, "seed48"));
    // the public seed is the last 16 bytes of the 48 and the first half of the posted public key
    assert_eq!(hex::encode(&seed48[32..]), &s(row, "publicKey")[..32]);
}

#[test]
fn the_schedule_leaves_are_the_posted_ones() {
    let v = vectors();
    let sd = seed(&v);
    let sch = &v["schedule"];
    assert_eq!(
        hex::encode(rule_b::leaf(
            &sd,
            0,
            rule_b::SCHEME_SCHEDULE,
            rule_b::USE_PUBLIC,
            0
        )),
        s(sch, "seed")
    );
    for (i, want) in sch["leaf_secrets"].as_array().unwrap().iter().enumerate() {
        let got = rule_b::leaf(
            &sd,
            0,
            rule_b::SCHEME_SCHEDULE,
            rule_b::USE_SECRET,
            i as u32,
        );
        assert_eq!(hex::encode(got), want.as_str().unwrap());
    }
}

#[test]
fn expand_refuses_zero_and_more_than_sixty_four_bytes() {
    let l = [7u8; 32];
    assert!(rule_b::expand(&l, "x", 0).is_err());
    assert!(rule_b::expand(&l, "x", 65).is_err());
    assert_eq!(rule_b::expand(&l, "x", 64).unwrap().len(), 64);
}

fn b58check(s: &str) -> Vec<u8> {
    const A: &str = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut n: Vec<u8> = vec![0];
    for ch in s.chars() {
        let mut carry = A.find(ch).unwrap() as u32;
        for b in n.iter_mut().rev() {
            carry += (*b as u32) * 58;
            *b = (carry & 0xff) as u8;
            carry >>= 8;
        }
        while carry > 0 {
            n.insert(0, (carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let (body, chk) = n.split_at(n.len() - 4);
    use sha2::{Digest, Sha256};
    assert_eq!(
        &Sha256::digest(Sha256::digest(body))[..4],
        chk,
        "base58 checksum"
    );
    body.to_vec()
}

const EIP3_0: [u32; 4] = [44 | HARDENED, 429 | HARDENED, HARDENED, 0];

#[test]
fn the_bip32_code_reproduces_the_eip3_depth_four_xpub_vector() {
    let v = vectors();
    let x = b58check(s(&v, "eip3_xpub_depth4"));
    let n = reveal::descend(&reveal::master(&seed(&v)), &EIP3_0).unwrap();
    assert_eq!(x[4], 4, "depth byte");
    assert_eq!(&x[13..45], &n.chain);
    assert_eq!(&x[45..78], &reveal::public(&n.key).unwrap());
}

#[test]
fn an_honest_reveal_verifies_at_depths_two_three_and_four() {
    let v = vectors();
    let m = reveal::master(&seed(&v));
    let path = [44 | HARDENED, 429 | HARDENED, HARDENED, 0, 7];
    let box_key = reveal::public(&reveal::descend(&m, &path).unwrap().key).unwrap();
    for d in [2, 3, 4] {
        let node = reveal::descend(&m, &path[..d]).unwrap();
        assert!(
            reveal::verify_reveal(&node, &path[d..], &box_key),
            "depth {d}"
        );
    }
}

#[test]
fn a_node_whose_chain_code_was_shown_can_be_revealed_by_anyone_who_breaks_its_public_key() {
    // The attacker saw (public key, chain code) of the depth-3 node, as a Ledger host or `tachys wallet pubkey` shows
    // it. A quantum computer turns the public key into the private key; here the test hands it over, which is all that
    // machine adds. The attacker's reveal then verifies at depth 3 and at depth 4.
    let v = vectors();
    let m = reveal::master(&seed(&v));
    let path = [44 | HARDENED, 429 | HARDENED, HARDENED, 0, 7];
    let box_key = reveal::public(&reveal::descend(&m, &path).unwrap().key).unwrap();
    let shown = reveal::descend(&m, &path[..3]).unwrap();
    let broken = reveal::Node {
        key: shown.key, // what the oracle returns for public(shown.key)
        chain: shown.chain,
    };
    assert!(reveal::verify_reveal(&broken, &path[3..], &box_key));
    let below = reveal::descend(&broken, &path[3..4]).unwrap();
    assert!(reveal::verify_reveal(&below, &path[4..], &box_key));
    assert_eq!(reveal::deepest_safe_reveal(Exported::Depth3), Some(2));
}

#[test]
fn a_node_nobody_has_seen_does_not_land_on_the_box_key() {
    // Not a proof (that is a 2^-256 argument), a check that the verifier is not trivially satisfied.
    let v = vectors();
    let m = reveal::master(&seed(&v));
    let path = [44 | HARDENED, 429 | HARDENED, HARDENED, 0, 7];
    let box_key = reveal::public(&reveal::descend(&m, &path).unwrap().key).unwrap();
    for i in 1u8..=50 {
        let fake = reveal::Node {
            key: [i; 32],
            chain: [i.wrapping_mul(7); 32],
        };
        assert!(!reveal::verify_reveal(&fake, &path[2..], &box_key));
        assert!(!reveal::verify_reveal(&fake, &path[3..], &box_key));
    }
}

#[test]
fn the_deepest_safe_reveal_follows_what_was_exported() {
    assert_eq!(reveal::deepest_safe_reveal(Exported::Nothing), Some(4));
    assert_eq!(reveal::deepest_safe_reveal(Exported::Depth4), Some(3));
    assert_eq!(reveal::deepest_safe_reveal(Exported::Depth3), Some(2));
    assert_eq!(reveal::deepest_safe_reveal(Exported::Master), None);
}
