# Where it stands, and what is next

## Before it should hold real funds

Done:
- Seed phrases can be encrypted at rest: on the command line when a password is given (plain text otherwise, and
  `setup` says so), always in the app, where they open only with the screen lock if the phone has one, or with a
  password of the wallet's own if it was given one (finding 65).
- The tip rule holds a chain to consecutive heights and to the chain's own limits on a change of difficulty.
- The tip is chosen by work, not height, on every path, with a floor that remembers the last agreed tip.
- A payment is never reported sent, failed or confirmed on a node's wording: only on proofs, exit codes and fields.
- Several rounds of review by AI models, some given the code cold, and the fixes that followed
  (`research/findings.md`, 44 to 50).
- Payments made and received on mainnet, from a phone and from the command line, in small amounts.
- A malformed box proof no longer stops the core, in either build: the proof is walked with every bound checked
  before the verifier sees it (finding 52). Measured first, it was worse than this list said: most malformed proofs
  panicked the verifier, and a deeply nested one overflowed the stack of the command-line build too.
- A forged chain has been run against a live client (findings 53 and 55, `tests/forged_chain.rs`), and a first run
  now links the agreed chain back to the release checkpoint, so that a forger must mine every header from it to a
  tip as high as the time since implies: what ten headers at the floor bought before (a fake payment proven to a new
  install) now costs about four hours of the whole network's work with a checkpoint a day old, about a day's with
  one nine days old (arithmetic). A first run on mainnet fetched 1.7 MB in 15 s.
- A payee facing a dishonest payer has been run on the rig (finding 54, `rig/dishonest-payer.sh`): a receipt whose
  payment was double-spent is never accepted, and the same holds after a reorganisation undoes a confirmed one.
  Where the wallet can know a payment is dead it says `void`, and a box whose block left the chain is `undone`,
  instead of "not yet" or "spent"; and a payee given only a box id takes the payment from a node's pool, its body
  checked against the box id and its signatures against its coins, and so tells a late payment from a double-spent
  one (findings 56, 59).
- Bytes from nodes, peers and pages fuzzed through the decoders that read them, from seeds made in the tests (peer
  messages: synthetic); box proofs failed (findings 52 and 57), and once the signing library's own decoders: a type
  nested thousands deep ran it out of stack, and it is now built from a fork that refuses such bytes (finding 78). The
  JSON of REST answers was not fuzzed.
- The phone screens after the changes (Restore, Receive, Send, consolidation, Sign) run on the Galaxy Note 2 on
  testnet, and two faults found there fixed (finding 58).

Open, in the order they matter:
1. **No person outside the project has reviewed it.** Reviews by models, inside and outside, are recorded in the
   findings (44 to 50, and 59); none is a person's.
2. **What a first run costs, and what it still trusts.** Linking to the checkpoint grows with the checkpoint's age
   (about 0.2 MB a day on mainnet): a release must carry a recent checkpoint (`anchors/`), and that checkpoint is the
   release's word. A wallet that agreed on a tip before finding 55 was not made to link.
3. **A payment dropped from every pool before the payee first asks** cannot be told from one never sent, from a box
   id alone. One confirmation can be undone: the wallet says `undone` only when the block it was confirmed under is
   within the headers it keeps (ten to sixteen: twenty to thirty-two minutes on mainnet); a deeper reorganisation reads
   as `spent`. `undone` has been shown in a test, not on the rig.
4. **The decimal places of a token** not shipped with the app are what a node reported, not something proven.
5. **Nodes are asked over plain HTTP** unless they offer HTTPS: what is asked (addresses) and sent (payments) can
   be read on the way, though not altered without the proofs failing. A node, or anyone on the path, can still
   slow every request down to the two minutes each may take.
6. **A node that is always a block ahead of the peers** gives proofs that settle nothing: boxes stay "seen" and
   payments "waiting" until a sync lands on a block the peers have reached. The only testnet node did this through
   most of our runs (it mines); the app now shows such coins apart instead of as nothing. A proof at a named header (over the
   peer protocol, `node-patches/`) would remove the wait. A sync now also reads a proof at the agreed tip after nodes
   have added headers above it, so such nodes no longer lock out an honest one; `prove_any` (signing requests,
   `wallet receive --pools`, `tachys boxes`) still reads only the newest four stored headers, and takes a proof
   against one above the agreed tip. A Babel offer is read as a sync reads, and only a proof at or below the
   agreed tip is used.
7. **The scalar arithmetic the signing library uses** carries an advisory (RUSTSEC-2026-0387); what was checked
   and what was not is in finding 48. The library itself is built from a fork that adds two of the reference
   node's rules (finding 78): the commits are not yet in ergoplatform/sigma-rust. One is offered there as pull
   request 1072 since 2027-01-01; the other is another author's open pull request (1035), which no maintainer there
   has reviewed (this project's check of it against the v6.0.8 jar is on the pull request). Whether the chain holds
   a box either rule refuses was not looked for. Other rules of the reference the library may lack were not surveyed
   past sigmastate 6.0.7.
8. **Testnet has no difficulty floor to speak of** (its checkpoint's difficulty divided by 1024 is nothing), and
   its default quorum is two network groups. Linking to the checkpoint now holds it to the difficulty rule all the way.
9. **The release checkpoint and seed list age.** The difficulty floor halves every thirty days from the checkpoint,
   and a first run fetches more as it ages; a release should carry a recent one (`anchors/`, `seeds-*.txt`).
10. **The app on other phones, and its release build**: the screens were run on the Note 2 with a debug build, and a release build
    signed with a debug key was started and synced there (finding 81);
    not on the Pixel 6 since, not with the camera, not on mainnet.

## Toward a true NiPoPoW wallet

The verifier is here (`tachys-verify`: eleven checks on a proof, the node's difficulty rule ported) and the wallet
does not use it to choose a tip, for two reasons found by measuring (`research/findings.md`, 2 and 4):
nodes today serve only a stored proof from their last snapshot, weeks behind the tip, and the proof format does not
bind a proof's prefix to work. So the tip is learned from the headers peers push, checked against a checkpoint the
release carries: checkpointed SPV. What would change that:

- Node PR #2461 (proof construction and an interlink commitment), followed and not yet merged. It changes the
  proof form; `vectors/pr2461-full-root-proof.bin` and its test hold today's behaviour in place until it is.
- A proof served for the current tip, not the last snapshot.
- A forged proof above the checkpoint, as the direct test of the work and floor checks. (Forged headers are now run
  against the live client, finding 53; a forged NiPoPoW proof is not.)
- Comparing two proofs by accumulated difficulty rather than by how many superblocks each has (Miller et al., CCS
  2025; ergo#2961, its Gap 2): a prototype comparator in `tachys-verify/src/miller.rs`, not used by the wallet.

## Toward the wallet as a peer

A light wallet today is a client of servers. The pieces here make it a small participant in the peer network
instead, which as far as we know is new for Ergo:

- It speaks the peer protocol itself and declares truthfully what it is (`good-neighbour.md`).
- **Box proofs over the peer protocol** (messages 92 and 93): a prototype, and a node patch that is not merged
  (`node-patches/`). With it a wallet needs no REST port at all. Wanted before it is proposed: the header carried
  in the answer, and rate limits on the node's side.
- **Wallets serve each other**: one that has verified a tip passes its headers on (`tachys serve`), relays a proof
  request to its node, and carries a signed payment for a wallet that has no route. Run on the rig
  (`rig/`), not on a public network.
- Next: carry only for known wallets; local discovery of serving wallets; a proof-carrying address lookup over the
  peer protocol; regular syncs that fetch the headers since the stored one in batches, as a first run's linking now
  does (finding 55), instead of only the newest few.

Ideas for this, none started (2026-11-24):

- **Peer lists over the peer protocol** (messages 1 and 2). `--node auto` asks a few well-known nodes' REST ports
  which peers they know; a peer answers the same question over the protocol the wallet already speaks, and its
  answer carries each peer's REST address where it publishes one. It would refresh the seed list and find REST
  candidates without those few nodes. A peer's list is anyone's word: it adds to the seeds and never takes their
  place, since whoever writes the seed list chooses every peer.
- **A payment handed over with its proofs.** The payer gives the payee the signed payment, the box proofs for
  what it spends and the header those are against; the payee checks them against the chain it has verified, before
  any node has seen the payment. It shows the coins were there at that header, not that they are unspent now
  (`design.md`: an offline double spend needs funds committed in advance).
- **Other carriers than a socket.** The same message bodies over a QR code (about 3 KB each, so several for a
  payment with proofs), NFC, Bluetooth or local Wi-Fi. Two phones face to face then need no address and no route
  through a NAT. It asks that the codec stay free of socket code, which `wire.rs` is except for `Connection`.
- **A declared address, for a wallet that serves and is always on.** It is how others would find it. It ties an
  address on the network to a wallet, and a node told of it will pass it on and call it as it would a node: to be
  declared to wallets only.
- **Wallets knowing each other.** A peer feature of its own that says what a wallet serves (headers it has verified,
  a relayed proof, a carried payment). The reference node leaves out a feature it does not know and keeps the rest of
  the handshake (checked on the v6.0.8 jar), and ergo-node-rust marks itself a proxy this way. A feature id is shared
  by every implementation, so it is proposed to the maintainers first, not picked.
- **Stealth payments.** The proposal (EIP-41, an open pull request on ergoplatform/eips since 2023, not adopted) has
  the payee scan the chain for its boxes, which a wallet without a node cannot do cheaply. Handed the box and the
  one-time key directly, it would not need to. This hides who was paid on the chain; it does nothing for the
  network address above.

## Smaller things

- The codec against the reference node. It was read against the node's source (its branch `v6.0.10`; the same files as the release
  v6.0.9) field by field in findings
  79 and 80, and follows it but where it says otherwise here. The largest frame taken is 8,194,304 bytes where the
  node's `MaxMessageSize` is 16,388,608: that is the largest `Modifiers` message a node writes, so nothing the
  wallet asks for is cut off, but it is a choice and not the node's limit. A REST address is kept only if it reads
  as `scheme://…`, where the node keeps what its own URL reader takes. A feature the node would drop is kept, as
  it came. A header in a sync message is taken as bytes under 1000 and judged by whoever asked, where the node reads
  it as a header at once. And what the codec writes is held to what a node can read: it writes no message of no
  modifiers and none past a limit, where the node's writer would. Not compared: a handshake's two names (the node
  reads them in its platform's character set), and what the node does with two modifiers of one id in a message.
- A peer that pushes a header heavier than its parent allows is no longer refused as a whole: that header is not
  taken as its tip and the chain under it is judged instead. A warning when a peer pushes such a header would keep the
  signal.
- Rig tests the public networks cannot give: congestion, a lying node; and a shallow reorganisation, where `undone`
  would show (finding 54): JVM nodes need mining on demand, since the rig switches mining only by relaunching a node,
  after which the nodes did not always reconnect. The rig's devnet retargets difficulty its own way, not within
  mainnet's limits: a recipe must keep one miner at a steady rate (a network file's `epoch_length` says 16 for it).
- Accepting a payment by its signed transaction as well as by a box id (most counterparties hand over a transaction
  id; a transaction id alone does not name the coins without a node's word).
- The peer protocol's codec is the wallet's own (finding 72), held by tests to the vendored one, which is no longer
  in the program; four rig recipes pass on it. The app has synced and paid with it on a phone (a Note 2,
  mainnet). Still to do: its messages that only the rig uses (box proofs, a carried payment) are written by
  hand in `lib.rs` with the codec's reader and have no second implementation to be held to; and the vendored
  crates could leave the repository. Findings 79 and 80 are the case for it: the copy is another node's and not
  the reference's, it had the session id wrong when the wallet's codec was held to it, and each place the two are
  now known to differ is an exception written into the tests. What would take its place is bytes recorded from a
  reference node for each message (one test has such bytes now, worked by hand from the source), and a stand-in
  of the wallet's own for the tests that use the copy as a node. (Four of the vendored tests go by the clock;
  `cargo tests` and CI leave them out.)
- The in-process binding with a key. The app now runs the core in its own process (`crates/tachys-c`, finding 64);
  on the Note 2 that has synced, drawn a QR code beside a sync and renamed a wallet, all with a read-only wallet.
  A seed has been sealed and opened this way with a wallet's own password, and a payment made each way on mainnet
  (finding 65); a signing request has not been run this way on a phone, nor a seed behind the screen lock, nor the
  arm64 library.
- A wallet's own password in the app (finding 65): nothing tests the screens; a wrong password is said at the foot of
  the wallet's settings, which may be off the screen; the app lock and Remove of a screen-lock wallet still ask for
  the phone's lock; a wallet's guard is changed only by restoring it.
- Testnet's difficulty fell to 1 (seen 2026-11-24 UTC), under the floor a wallet that had synced there remembers:
  such a wallet takes no header from testnet's peers. Not looked into further.
- The app on other platforms (`platforms.md`, finding 66). The screens are shared code and run on Linux; Windows and
  macOS are the same code and untried. For an iPhone the shared code is ready (finding 67) and there is a draft of its
  hooks that has never been compiled; there is no app, and nothing has been built for an Apple target. On a computer:
  no installer tried, no camera, and nobody has looked at the window.
- The app's sources are split by what they do, and the wallet's too (finding 71). What the app makes of the core's
  answers is tested for a payment's outcome, a derived address and a wrong password (`vectors/app/`, finding 61), and
  its reading of the wallet file and its own wallet logic against the core (findings 70, 71); what it reads of a
  sync, a receipt and an offer list is not, and one test draws a screen.
- A fee paid in a token from the app (finding 68): paid once on mainnet; the Send screen's keeping the fee back has no
  test; when a node stays a block ahead the app can still only say the offers could not be checked and be asked again.
- The fuzz targets (`fuzz/`: box proofs, peer messages, signed bytes, headers) have run for minutes, not days, and
  not in CI; the JSON of REST answers has no target.
- The fuzzing ran on the build machine; none of it has run in the phone build. A panic there is now caught and
  answered (code 70), as on the build machine; a stack overflow or an abort inside the core would end the app, where
  it used to end only the core's own process (finding 64).
- A box seen only in a block above the agreed tip can still be dropped by a settled proof below where it was seen;
  boxes confirmed under the agreed tip are kept (by reading, not tested).
- A peer whose pushed headers do not follow one another (the reference node pushes tip, tip-16, tip-128, tip-512)
  has its highest taken as its tip, so a lone cheap header among such headers becomes that peer's tip. It only
  decides that peer's own vote.
- `tachys tips` applies the remembered difficulty floor exactly, so it would refuse an honest largest fall in
  difficulty that rounds into the window `extend_chain` allows.
- The proof-of-work hit is computed in `tachys_verify::pow`, not by the library's `Header::check_pow`, which panics on
  a header with a table index of 0 at the sigma-rust revision pinned (sigma-rust issue 964): a peer could make one
  without work and stop `tips`, or abort the phone app. It agrees with the library on every real header in
  `vectors/` and with the reference node on two index-0 headers; once a sigma-rust release carries the fix, it can go
  back to the library. The research module `miller` still reads levels through the library's `max_level_of`, on
  the repository's vectors only.
- One command at a time writes a wallet (finding 70). The chain a state directory keeps (`tips`) is several files,
  each written whole but not as a set: two `tips` at once on one directory are not kept from mixing them. The app
  runs one at a time; the command line does not stop two.
- Left from an outside model's review (finding 73): `outbox --peer` removes a held payment once a node has asked
  for it over the peer protocol, where `outbox --rest` keeps it until a proof shows it in a block; only the rig
  uses the first. `pay` tells an agent not to pay again after `outcome_unknown` and does not itself refuse a second
  payment (the first is counted against the day's limit). A held payment whose file can no longer be read is set
  aside with the boxes it promised still expected. The app knows a wallet with a password of its own by a mark
  beside the wallet file; with the mark gone on a phone it asks for the screen lock. A request signed in the app is
  remembered under the wallet chosen when it ends, not the one that signed.
- Every call starts a runtime with a thread for each core and ends it, as each run of the program did. An outside
  reviewer took that for waste on an old phone (finding 70); not measured, so not changed.
- The CI job that builds the phone libraries (`phone-core`, finding 70) has run and passed on GitHub (2026-11-25):
  both libraries built there, within a few hundred bytes of those built here. The release workflow, whose actions
  were pinned in the same change, has not run since; it runs only on a version tag.
