//! Post-quantum transition, research only: nothing in the wallet calls this crate yet.
//!
//! - [`rule_b`]: post-quantum key material from the wallet's own seed phrase, by the rule posted as "option B"
//!   (`ergo-pq/v1`): HMAC-SHA512 only, every level hardened, no public key anywhere in the tree, so no extended
//!   public key can ever be exported and a quantum computer that breaks secp256k1 learns nothing about these keys.
//! - [`reveal`]: which BIP32 node a seed-knowledge rescue may reveal, given what the wallet has exported. A rescue
//!   that reveals a node whose chain code has left the device can be forged by anyone who can recover a private key
//!   from a public key; the deepest node whose chain code never left is the deepest safe one.
//!
//! The vectors are those of the posted derivation (`vectors/pq/derive-B.json`, copied from the skunkyard research
//! repository, CC0). Nothing here signs or spends.

pub mod reveal;
pub mod rule_b;
