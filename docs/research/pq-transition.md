# Post-quantum transition: what a wallet has to do, built as a branch

Branch `pq-transition`, started 2026-12-05. Research only: nothing here is called by the wallet, and nothing signs or
spends. The question is the holder's side of a post-quantum transition on Ergo. What does a light wallet on a cheap
phone have to hold, derive, show and refuse so that its owner's coins survive a machine that breaks secp256k1? The
evidence for the chain side (exposure census, threat matrix, rescue rule, grace window) is in the skunkyard
research repository (`research/pq/`).

## What is here

`crates/tachys-pq`, with tests that need no network (`cargo test -p tachys-pq`, 10 pass):

- **Rule B (`ergo-pq/v1`) key derivation**, as posted on the forum (topic 5385, "option B"). Its root is HMAC-SHA512
  of the seed under the domain string `ergo-pq/v1`, every level is hardened, and no curve is involved. All posted
  vectors are reproduced: root, vault leaves and seeds, the SLH-DSA-SHA2-128s seed, and the eight schedule leaves.
  `expand` is `HMAC-SHA512(leaf, label)[..n]` with `1 <= n <= 64`. A counter form, written into one draft EIP, gives a
  different seed and is not used (skunkyard `research/pq/rule-b-crosscheck/`).
- **The rescue reveal rule.** A rescue reveals a BIP32 node and the path from it down to a box's key. Anyone who has
  seen that node's chain code can do the same once secp256k1 falls, so the deepest safe node is the deepest one whose
  chain code never left the device. The tests show three things. An honest reveal verifies at depths 2, 3 and 4. A
  depth-3 node whose extended public key was shown can be revealed by anyone holding a key-recovery oracle. A node
  nobody has seen does not land on the box key.

## A finding about this wallet: `wallet pubkey` exported depth 3 (fixed on main, PR #3)

`wallet pubkey` (`crates/tachys-cli/src/wallet/mod.rs`, `cmd_pubkey`) shows the extended public key of
`m/44'/429'/0'`, so the serialized depth byte is 3. Two consequences, both from reading the code:

1. **Post-quantum.** Once that key has been shown, a quantum attacker can derive the private key of every address of
   account 0, including addresses that never received a coin. A seed-knowledge rescue must then reveal depth 2
   (`m/44'/429'`), which exposes every account, instead of depth 4, which exposes only the receive chain. A wallet
   that never ran `wallet pubkey` can make the narrowest rescue of any wallet surveyed.
2. **Watching from another wallet.** The code comment says the layout is ergo-appkit's `Bip32Serialization`. That is
   true of the layout but not of the depth. Appkit's `parseExtendedPublicKey` ignores the depth byte and gives every
   key the path `m/44'/429'/0'/0` (`common/src/main/java/org/ergoplatform/appkit/Bip32Serialization.java:80-92`).
   `Address.createEip3Address(index, …, key)` then derives child `index` directly. An appkit-based watcher fed
   tachys's key would compute `m/44'/429'/0'/i`, not `m/44'/429'/0'/0/i`, so it would show other addresses. This is
   read, not run. What appkit itself exports is depth 4 (`serializeExtendedPublicKeyToHex` derives
   `eip3DerivationParent()` first; its test vector's depth byte is `04`). Nautilus also exports that node, but writes
   its depth byte as 0.

**Fixed on main (PR #3, 2026-12-05, finding 76):** `wallet pubkey` now exports `m/44'/429'/0'/0` with depth byte 4,
byte-identical to appkit's export, and appends each showing to `pubkey-shown` beside the wallet, the record item 1
below needs. Point 2 was then run, not only read: appkit and Nautilus each showed 0 of 3 right addresses from the
old key and 3 of 3 from the new (skunkyard `research/pq/xpub-interop/`). A key exported before the fix has to be
exported again.

## Next, in order

1. An exposure report for the wallet's own boxes: which keys are public on chain (all P2PK), whether an extended key
   was ever exported (`pubkey-shown`, recorded since PR #3), and therefore the deepest safe rescue node.
2. A receive option to a hash-committed vault address derived by rule B, on testnet only, behind a flag.
3. The sign-once guard for one-time keys, ported from the TypeScript signer (`UsedStore`). It records what it signed
   before broadcast and refuses a second message under the same key. This matters for a light wallet because a node
   can hide a box from it (README, trust model), which could lead it to sign twice.
4. The policy file rule: no agent may start a post-quantum spend; it needs the owner.
5. Signing times for WOTS+ and SLH-DSA-SHA2-128s on the cheapest phone the app runs on.
