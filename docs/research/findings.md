# What was learned, in the order it was learned

This is the project's log: each finding is what was tried, what was measured and what changed, with the run log
it rests on (`runs/`). It is long and it is evidence, not an introduction; start at the README. Findings are
numbered and never renumbered, because the code's comments cite them. Later findings correct earlier ones; where
they disagree, the later one is how the code stands. Commit ids and the branch name some entries cite belong to the
project's history before publication, which is not part of this repository. Wallet addresses are left out and the
ids of boxes and transactions are cut short: they are a private test wallet's, and the logs' point is what was
measured, not whose coins they were.

1. **Size is not the problem.** A mainnet proof is about 160-180 KB on the wire; checking it takes
   tens of milliseconds and a few MB of memory on a desktop. The core library (verify, box proofs,
   key derivation, signing) builds to 2.0 MB for arm64 and 1.3 MB for 32-bit ARM.
2. **Over the peer protocol, nodes serve only a stored proof from the last snapshot height.** 49 of 83
   mainnet peers answered a proof request; 46 sent byte-identical proofs ending at height 1,880,052,
   about 50 days behind the tip (`docs/research/runs/2026-11-13-wide-sync.txt`). The node refuses any other
   parameters or header. So a peer-protocol client gets a proof up to 52,224 blocks old and must
   then fetch every header after it: up to about 11 MB.
3. **Current proofs exist only over REST.** Fifteen peers advertised a REST address; twelve of those
   advertise the same one. Proofs from the three distinct servers all passed the checks and agreed on
   a tip three minutes old (`docs/research/runs/2026-11-13-rest-check.txt`).
4. **The proof format does not bind interlinks to header work**, so the prefix of a proof carries no
   weight in the checks. What is verified is: genesis id, ten recent linked headers with real work at
   a checked difficulty, and the epoch headers that difficulty rests on. That is checkpointed SPV in
   a NiPoPoW envelope. The superchain argument needs the binding proposed upstream.
5. **The published Rust verifier cannot be used as is**: on its development branch it accepts a first
   proof unvalidated and fails real interlink proofs. tachys carries its own checks.

6. **A wallet with a recent checkpoint needs no proof at all.** Peers push their tip header unprompted
   in their sync message (the reference node sends tip, tip-16, tip-128, tip-512; the Rust node sent
   50 consecutive headers). `tachys tips` listened to those, fetched nine parent headers from one
   peer, checked work, floor and linkage, and counted three network groups whose tip sat on that
   chain: 26 KB received, nine requests, tip 197 s old (`docs/research/runs/2026-11-13-tips-1.txt`).
   Caveat from the same run: only 3 of 11 connected peers pushed within 45 s, and the five that did
   not were held open for the full 45 s. The wait must be short, or the push provoked.

7. **Silent peers answer one sync message at once, and the whole tip sync fits in about 16 KB.** Offering
   a verified header that is behind the tip (never ahead: see `docs/good-neighbour.md`) makes a
   reference node reply with its own headers within about 100 ms. Latest run
   (`docs/research/runs/2026-11-13-tips-4-warm.txt`): 5 connections, 3 messages sent, 6.8 connection-seconds
   held with failures counted, 15.7 KB received, 4.2 s, five network groups agreeing on a tip 106 s
   old. The ten-header chain came from headers a peer had already pushed.

8. **Box existence, and absence, can be proven against the agreed tip for a few KB.** `tachys boxes`
   takes box ids handed over by a payer (no index, no address revealed) or looks an address up on
   an indexed node, and checks the node's batch proof against the state root of a header the peers
   agreed on. A made-up id comes back proven absent. Receipt path: one request, 3.3 KB
   (`docs/research/runs/2026-11-13-boxes-1.txt`). The proof endpoint is REST-only today.

9. **A wallet can keep its own state from receipts.** `tachys wallet new` makes a key, an address and
   a birthday height; `wallet receive --ids` accepts a box only if it is proven unspent *and* pays
   our address; `wallet status` re-proves the tracked boxes in one request and drops spent ones;
   `--reconcile` adds an address lookup. Live: a real box paying someone else and a made-up id were
   both refused (`docs/research/runs/2026-11-13-wallet-1.txt`). The accept path has not run live yet: the test
   address holds nothing. Research only: the seed phrase is stored in plain text (sealed since finding 41).

10. **Restore is seed phrase to address to current boxes, with no history.** `tachys wallet restore`
    derives the address, asks each given node what it lists, and proves the union against the agreed
    tip. A funded test wallet with history came back as 21 boxes and 20.29 ERG, the same from two
    nodes and matching an independent explorer's confirmed balance, for 59 KB
    (`docs/research/runs/2026-11-13-restore-1.txt`). A later `wallet status` re-proves the tracked boxes
    without any address lookup. Only the first address of the standard path is derived.

11. **The whole payment loop runs on testnet.** A restored payer wallet built and signed a 0.1 ERG
    payment, a testnet node accepted it, and the payer printed the output box id as the receipt. After
    one block the payee wallet accepted that receipt (proven unspent, pays its address: 1.7 KB, no
    address lookup), and the payer found its change box from its own record, also without a lookup
    (`docs/research/runs/2026-11-13-testnet-payment-loop.txt`). Balances reconcile to the nanoERG including
    the fee.
12. **On a fast chain the node is usually a block ahead of the agreed tip.** The wallet extends its
    chain by up to three headers that link onto the agreed tip and pass the work checks. Those rest
    on one node plus their own work; a box-proof answer that named its header would remove the guess.

13. **Box proofs work over the peer protocol when the node names its block.** A 96-line patch to the
    v6.0.8 node (`node-patches/0001-box-proof-message.patch`) adds a request (ids) and an answer (the
    block id the proof is against, then the proof). Against a patched node on a private devnet
    (`rig/devnet.sh`), tachys proved a real box present and a made-up id absent with no REST call:
    the node was two blocks past the agreed tip, so tachys fetched exactly those two headers by id,
    checked that they link and carry work, and verified the proof against the named block
    (`docs/research/runs/2026-11-13-devnet-boxproof-p2p.txt`): 4 requests, 1.6 KB. Prototype only: no rate
    limit yet, and the node side was exercised by this one client.

14. **Declaring the truthful light mode makes tachys a quieter neighbour.** The reference node consults a
    peer's declared mode in three places. Measured on our devnet: a node bootstrapping from a NiPoPoW
    proof asked a no-mode tachys for a proof 10 times in 30 s, and a light-mode tachys never
    (`docs/research/experiments/2026-11-13-mode-declaration.md`). A normally syncing node asked tachys for
    nothing under any declaration, but sent it 50 KB of inventory in 30 s. tachys now declares the
    light mode by default; no new protocol surface was needed.
15. **Offering an old header is expensive.** A first-run sync that offered the release checkpoint to
    every peer drew about 400 announced header ids from each (66 KB in total). tachys now switches to
    a recent verified header as soon as any peer supplies one.

16. **The wallet flow passes as a rig recipe.** `rig/light-wallet.json` and `rig/light-wallet.sh` run on
    the peeryard rig: a v6.0.8 miner carrying the box-proof patch and an unpatched v6.0.8 release
    follower, each in its own namespace. In one run (`docs/research/runs/2026-11-13-rig-light-wallet.txt`): tip
    sync from both nodes; a payment from the node's wallet accepted by receipt over the peer protocol
    (one request, 366 B, the accept path's first live run); the same request to the unpatched node
    got no answer, no penalty and no ban, and that node kept answering afterwards; tachys paid back
    and found its change from its own record, balance exact.
17. **The fee output's script depends on the network's reward delay.** The Rust library hard-codes
    mainnet's; a network with another delay refuses the payment as carrying no fee. tachys takes the
    script per network.

18. **One wallet can learn the tip from another, with no full node in its path.** `tachys serve` pushes
    the chain a wallet last verified to any peer that connects and answers header requests for it.
    On the rig (`rig/light-overlay.*`, `docs/research/runs/2026-11-13-rig-light-overlay.txt`) a wallet in a
    namespace with no route to the full node synced from a serving wallet: one connection, nothing
    sent beyond the handshake, 2.2 KB received, and the same tip the full node holds. When the
    serving wallet handed out a chain with one header's work broken, the client refused it. The
    client applies the same work, link and floor checks to a wallet as to a node, so a serving
    wallet is just one more voice; what it serves is static until it syncs again.

19. **A wallet with no connection can still pay, through another wallet.** On the rig
    (`rig/store-forward.*`, `docs/research/runs/2026-11-13-rig-store-forward.txt`) a payer wallet cut off from
    the node signed a payment offline and wrote it as a parcel (291 B of transaction); a carrier
    wallet took the parcel over a wallet-to-wallet connection and later submitted it to the node the
    way nodes do among themselves (announce the id, deliver on request); the payment confirmed, and
    the payer, once reconnected, found its change from its own record. No wallet made a REST call
    anywhere in the recipe: tip, box proofs, handoff and submission all went over the peer protocol.
20. **A carrier checks a payment before it submits it.** Once online, it proves every input unspent
    against its agreed chain and verifies the spending proofs against those boxes. In the same recipe
    three bad parcels were refused before anything reached the node: one with a byte of its
    spending proof flipped, one naming an input box that does not exist, and the genuine payment
    handed over a second time after it had confirmed (recognised as already on chain). The node's
    mempool never held the bad ones. Still open: carrying only for wallets one knows.

21. **A payee with no route to any node can check a receipt through another wallet.** `tachys serve
    --relay-proofs` passes a box-proof request to its own node and hands the answer back unchanged,
    together with any newer headers the answer depends on (fetched by id, linked and work-checked
    before they are served). On the rig (`rig/offline-payee.*`,
    `docs/research/runs/2026-11-13-rig-offline-payee.txt`) a payee linked only to the relaying wallet accepted
    a 0.1 ERG receipt (6 requests, 7.3 KB, five newer headers), saw a made-up receipt proven absent,
    and got nothing from a serving wallet with relay off. The relay adds reach, not trust: the payee
    verifies the proof and the headers itself. Passed three runs in a row after the fix below.
22. **The reference node discards anything that arrives in the same read as the handshake.** It parses
    the handshake out of the first chunk and drops the rest, so a client that sends its first message
    straight after its handshake sometimes loses it. Real-network latency hid this; the rig's
    zero-latency links showed it as an intermittent failure. tachys now waits 250 ms after the
    handshake. A cleaner design for the box-proof answer is to carry the block's header itself, not
    its id, which would also save a round trip.

23. **The whole command-line wallet builds for Android and is small.** With the `phone` profile (size
    optimised, same code): 3.37 MB for arm64 and 2.34 MB for 32-bit ARM, including the peer client,
    the vendored codec, an HTTP client with TLS, signing and all wallet commands. On the desktop the
    same build peaks at about 5.5 MB of memory for every operation measured (tip sync, re-proving
    21 boxes, verifying a 162 KB proof), with 0.07 s of CPU for a tip sync
    (`docs/research/runs/2026-11-13-resource-profile-host.txt`).
    Note (added on review): in this run and in the device runs of 24, 26 and 28 the 162 KB proof was older than
    the release allows against the machine's clock, and each log records `REJECTED [C8Recency]`. Verification
    runs every check and reports every failure (recency was the only one), so these times are for the whole
    verification, work checks included, ending in a rejection on age; they are not times for an accepted proof.
    The logs are kept as captured.
24. **It runs under Android 7 with 1 GB of memory.** In the Android emulator (API 24, x86_64, 1 GB RAM,
    2 cores) the wallet binary, pushed with adb, synced the mainnet tip (five network groups agreed),
    generated a wallet, and proved a funded address's 21 boxes against the agreed tip. Peak memory
    was about 3 MB in every step; verifying a 162 KB proof took 0.09 s (rejected on age; see the note under 23)
    (`docs/research/runs/2026-11-13-android-emulator.txt`). This is Android, not ARM: speed on a real low-end
    phone is still unmeasured.

25. **A serving wallet can keep what it serves current.** `tachys serve --follow-state` re-reads the chain
    its own `tachys tips` last verified and serves that. On the rig a client that reaches only the
    serving wallet saw height 21, then height 37 after the serving wallet had synced three more
    times with the node at 38 (`docs/research/runs/2026-11-13-rig-light-overlay.txt`, step 4).

26. **It runs on a real phone.** On a Pixel 6 (arm64, GrapheneOS, Android 17) over Wi-Fi, the arm64 build
    pushed with adb synced the mainnet tip (five network groups agreed, 24 KB first run, 12 KB
    second), generated a wallet, proved a funded address's 21 boxes, and verified a 162 KB proof in
    0.19 s (rejected on age; see the note under 23). Peak memory was 7.6 MB (`docs/research/runs/2026-11-13-pixel6.txt`). A Pixel 6 is far above the
    target device; an old 32-bit phone is the run that matters and is still to do.

27. **A first app runs on a phone.** `android/` is a Kotlin and Compose app with two screens modelled on
    the Ergo mobile wallet (wallet list, wallet detail) over the tachys core, which for now is the
    command-line binary run as a child process. On the Pixel 6 it watches a funded address, syncs the
    mainnet tip from peers, proves the address's 21 boxes, and shows the balance and six tokens with
    names from a small in-repo list (screenshots were taken; they are not in the public tree). The APK is 2.69 MB for arm64 and 2.29 MB for
    32-bit ARM, core included; cold start measured 0.8 s and 1.5 s; memory 151 MB PSS on that
    high-resolution phone, of which 46 MB is graphics. Speed and memory on an old phone are still to
    measure, and decide whether Compose stays.

28. **It runs well on an old phone, and Compose stays.** On a Galaxy Note 2 (2012; Exynos 4412 at 1.6 GHz,
    32-bit ARM, 1.8 GB RAM, LineageOS on Android 7.1.2) the command-line wallet synced the mainnet tip
    in 6.6 s with 2.3 MB peak memory, proved 21 boxes with 1.9 MB, and verified a 162 KB proof with
    its 127 work checks in 1.0 s (rejected on age; see the note under 23), about eleven times the desktop's time
    (`docs/research/runs/2026-11-13-note2.txt`). The app installed from the 2.29 MB APK, cold-started in 0.7 to
    0.9 s, and showed both screens with the proven balance and tokens (a screenshot was taken; screenshots are not in the public tree);
    Android reported 13 MB for the app (this ROM does not count graphics memory) and a median frame
    time of 8 ms with a 90th percentile of 113 ms over the first 51 frames. The operator's read: it
    works the same as on the Pixel 6.

29. **A payment from one phone to another, made in the app.** On testnet, a wallet created in the app on the
    Pixel 6 was funded from this machine, then paid 0.1 ERG to a wallet created in the app on the
    Galaxy Note 2 using the Send screen. Afterwards the Pixel showed 0.1989 ERG (0.3 less the payment
    and the 0.0011 fee, its change proven and no longer pending) and the Note 2 showed 0.1 ERG, each
    proven against the peers' agreed tip (a screenshot was taken; screenshots are not in the public tree). Both phones found their
    new boxes through the sync's address lookup; the Receive screen's receipt button was not exercised
    on a phone, because driving it by adb kept tripping over the keyboard. Flaws this exposed and
    fixed: autocorrect altering ids, the keyboard covering buttons and pushing the header off screen.
    Still open: the receipt disappears from the Send screen when you leave it; a hardware Enter key
    activates the header.

30. **Scanning and a Pending screen.** The app reads QR codes with the old camera API and the ZXing reader
    (the only library added; about 45 KB after shrinking, APKs now 2.77 MB and 2.38 MB), for a
    recipient's address, an address to watch, or a payer's receipt, which is checked as soon as it is
    read. Pending shows change waiting to confirm, payments waiting for network, and the last ten
    payments made from the phone with their receipts, kept locally and asked of nobody. Installed on
    both phones; the Pending screen and the camera permission prompt were seen on the Pixel 6. A
    scan itself has not been tested yet.

31. **Tokens, purpose, offline payments, and a simpler layout (after the operator's hands-on test).** Scanning
    worked in both directions between the two phones. Changes from that feedback: the QR button sits
    at the end of the field it fills; Send has an optional purpose, like a cheque's memo line, which
    travels in the receipt's QR code and is not written to the chain; Send can pay a token (the core
    builds, signs and tracks token payments, tested on testnet with a token minted for the purpose);
    a token the app has no shipped name for is looked up once on a node and stored, shown as "name
    as reported"; with no network, Send signs the payment and leaves it waiting, and the next sync
    that reaches the network sends it (core path tested on testnet from this machine; not yet tested
    on a phone). Details now reads: address, balance with a Pending line beneath it that opens the
    pending payments, tokens, then History with the finished payments and their receipts. The footer
    is Wallets and Settings.

32. **The payee can hold the payment itself.** When a payment is signed with no network, the receipt's QR
    code carries the signed transaction (334 bytes for a simple payment), not just a box id. The
    payee's wallet keeps it, expects the boxes that pay it, submits it on its own next sync, and adds
    the box only once proven. Tested on testnet from this machine: the payer signed and never sent;
    the payee's sync submitted it and proved 0.03 ERG. The app words this as a promise, like a
    cheque, until it is in a block. A payer who never sends is defeated; a payer who spends the same
    coins elsewhere first is not, and cannot be without funds committed in advance
    (`docs/design.md`). Not yet tested between two phones.

33. **Several payees, consolidation, burning.** One payment can pay several addresses for one fee
    (`wallet send --pay ADDRESS:NANOERG`, repeatable); `wallet consolidate` merges a wallet's boxes
    into one, which also shrinks later proofs; `wallet burn` destroys part of a token. Each ran on
    testnet: three payees in one transaction, 5.00 of a test token burned, three boxes merged into one.
34. **A wallet for programs and agents.** `tachys balance`, `tachys pay` and `tachys accept` each print
    one JSON object and need no knowledge of boxes or fees (`docs/agents.md`). `pay` obeys a policy
    file the wallet enforces itself: a cap per payment, a cap per day, an optional list of payees,
    tokens off unless allowed; with no policy file, paying is off. Every payment goes to a log with
    its purpose. On testnet: a payment within limits went through and its receipt was accepted by
    the payee; a payment over the limit, a token payment, and a payment with no policy were refused
    (`docs/research/runs/2026-11-13-agent-cli.txt`). The seed lists now ship inside the binary.

35. **Signing requests.** The wallet takes a static ErgoPay request (`ergopay:` followed by a reduced
    transaction, the form FreeDEX's phone route produces), says what the transaction does in its own
    words from the transaction itself (what you give, what you get back, what others put in and
    receive, the fee, and the net), proves any input that is not the wallet's own, and signs and sends
    only when told. On testnet from this machine a request was read, signed, sent and confirmed; a
    request that spends nothing of the wallet's, and one that holds no transaction, were refused
    (`docs/research/runs/2026-11-13-signing-request.txt`). In the app, "Sign a request" scans one, and an
    `ergopay:` link opens the app on the same screen; the Pixel 6 opened a request this way and
    displayed the reading. **A flaw this caught:** the first reading counted a box at the wallet's own
    address as someone else's money because the phone was not tracking it yet, and understated the
    cost tenfold; ownership is now decided by who can spend the box. On the Galaxy Note 2 the whole
    flow then ran in the app: the link opened it, the reading was right (two inputs, both the
    wallet's; net -0.0111 ERG), "Sign and send" was pressed, and the chain showed the two inputs
    spent and the change box created (a screenshot was taken; screenshots are not in the public tree). Not yet tested: a request
    built by FreeDEX itself (it has no testnet mode, so that means mainnet), and requests involving
    tokens or a contract box.

36. **A real swap, built by FreeDEX, read and signed by tachys, on mainnet.** The live FreeDEX page's
    phone-signing route built a swap of 0.2 ERG for SigUSD against the ErgoDEX pool. The wallet's own
    reading: two inputs, one the wallet's and one the pool box (proven unspent, 149,612 ERG deep);
    net -0.201 ERG and +0.03 SigUSD, the page's quote exactly. The Pixel 6 showed the same reading on
    its read-only wallet. Signed and sent from the machine holding the key; the node accepted it
    under the transaction id the page had shown, and after one block the wallet proved 20.092868012
    ERG and 0.03 SigUSD (`docs/research/runs/2026-11-13-mainnet-freedex-swap.txt`). This is the first
    contract input and the first two-way token movement through the wallet. A request replayed
    after it confirmed is refused (its input is spent). The reading now names tokens it knows and
    leaves out tokens that pass straight through.

37. **Wallet management, after the Ergo mobile wallet.** Several wallets per network, each in its own
    folder, sharing one agreed chain tip (fetched once per sync, not once per wallet). The "+" on the
    wallet list offers New wallet (shows the seed phrase to write down), Restore wallet and Read-only
    wallet. Restoring the phrase of a read-only wallet already on the phone turns it into a full
    wallet and keeps what it tracks; a different phrase over a read-only wallet is refused (both run
    on testnet in the core). Each wallet's gear page has its addresses, its name, Add an address,
    Display public key, Display mnemonic and Remove wallet. The phrase and removal ask for the
    phone's own screen lock; while a phrase shows, the screen cannot be captured. Settings gained an
    app lock (the phone's screen lock, asked whenever the app is reopened) and the node address per
    network. **Several addresses:** keys at m/44'/429'/0'/0/i; the balance counts all of them and
    change returns to the first. On testnet a wallet funded at two addresses made one payment that
    had to spend from both (`docs/research/runs/2026-11-13-two-addresses.txt`). **Public key:** laid out as
    ergo-appkit's Bip32Serialization does; the core reads the key back out of the bytes and derives
    the wallet's first address before showing it. Not checked against the Ergo mobile wallet's own
    display. **Not yet run on a phone screen:** the new app screens are built and the app starts on
    the Pixel 6 with its wallets, but nobody has tapped through them.

38. **Fees in a token (EIP-31, Babel fees).** `wallet send --babel TOKEN` pays the ERG a payment lacks
    out of someone's standing offer, putting tokens back into it at the offer's price. Offers are
    listed by a node, then each is proven unspent under the agreed tip and checked to sit under the
    Babel contract for that token: a node can hide an offer, not invent one. The cheapest offer that
    covers the shortfall is used. `wallet babel-offer` creates an offer and `wallet babel-list` shows
    the proven ones. On testnet a wallet with 500 token units and 0.0029 ERG could not make a payment
    needing 0.0036 ERG (refused: not enough coins); with the fee in tokens the same payment was
    accepted and confirmed, taking 0.0017 ERG from an offer for 17 units, and the offer box came back
    with that much less ERG (`docs/research/runs/2026-11-13-babel-fees.txt`). The app's Send screen has the
    choice for token payments. Not done: withdrawing one's own offer, showing the price before
    sending, chaining on an offer already spent in the mempool, and any run on mainnet or on a phone
    screen.

39. **What became of a payment.** The wallet remembers each payment it sends: the boxes it spends, one
    box it creates, and the signed transaction. Each sync reads the outcome off the same proof as the
    balance, asking nobody: its box exists, so it is confirmed; a box it spends is gone and its own
    box is absent, so its coins were spent elsewhere and it can never confirm; neither for ten
    blocks, so it is not included and its coins count as the wallet's again; otherwise it is waiting,
    and is sent again in case a node dropped it. While it waits, the coins it spends are not counted
    or spent again. A payment given up on is still watched, and becomes confirmed if it is included
    late. Confirmations are a lower bound: the tip height less the height at which the wallet first
    proved the payment in the chain, plus one. All four outcomes ran on testnet
    (`docs/research/runs/2026-11-13-payment-tracking.txt`). The app shows them under Pending and History, and
    the Send screen now looks up the best Babel offer and shows the price before anything is sent.
    Built for the phones and run on the Pixel 6 (finding 40).
40. **The new screens, by touch, on the Pixel 6 (testnet).** Worked as built: the plus page with its
    three choices; restoring a wallet from its phrase; the gear page (address, adding a second
    address, renaming, the extended public key); the seed phrase stopping at the phone's own
    screen-lock prompt, and nothing shown when the prompt is dismissed; Receive stepping between
    addresses; Sign opening the scanner with a wallet chooser; a token payment whose fee was paid in
    the token (1 TACH sent, 0.21 TACH taken for the fee, from a wallet holding 0.001 ERG), shown as
    waiting, then confirmed with a count after one block. Faults the screen found, all fixed:
    the offer lookup failed whenever the node was a block ahead of the wallet's agreed tip (it now
    refreshes the tip once and retries, and the core says why instead of "no offers"); a lookup
    could collide with the start-up sync (tip refreshes now run one at a time); the fee-in-token
    choice was offered to a wallet with enough ERG, which the core then refused (it is now offered
    only when ERG is short); the answer to Send appeared below the edge of the screen (the screen
    now scrolls to it); a page opened at the previous page's scroll position. Not exercised: app
    lock and seeing the phrase (both need the owner's screen lock), changing the node, a scan
    through the camera, mainnet, and the Note 2.

41. **Seed phrases are sealed at rest, the way ergo-wallet seals its secret.** Given a password
    (`--pass-stdin`, or `TACHYS_PASS`), `wallet new`, `wallet restore --embed` and `wallet encrypt`
    (which converts a plain-text wallet) write the phrase as ergo-wallet's `EncryptedSecret`: a key
    from the password by PBKDF2-HMAC-SHA256 (128000 rounds, 256 bits, 32-byte salt), then AES-256-GCM
    with a 96-bit nonce, in the same JSON fields. Checked both ways against a Java program that
    repeats ergo-wallet's `AES.scala` line for line: it opens what tachys sealed and tachys opens
    what it sealed (`docs/research/runs/2026-11-14-seed-encryption.txt`). Two things read off the source, not
    the docs: `AES.scala` cuts the cipher output after 16 bytes, so the field called `authTag` holds
    the first 16 bytes of ciphertext and `cipherText` ends with the real tag (kept as is, for
    compatibility); and ergo-wallet seals the 64-byte seed, where tachys seals the phrase, because a
    seed cannot be shown back as words. A sealed wallet without its password still knows its
    addresses, so it syncs, proves and receives; it refuses to sign, add an address, or show the
    phrase or public key. A wrong password fails the tag check; a sealed phrase that does not lead
    to the wallet's address is refused. Without a password the CLI keeps the phrase in plain text as
    before, and says so. **On the phone** the password is 32 random bytes that no one sees, wrapped
    by an AES key in the Android keystore that works only for 15 seconds after the phone's screen
    lock is given. Send, Sign and Display mnemonic always ask for the screen lock; creating or
    restoring a wallet, adding an address and the public key ask unless it was just given. The
    password and a phrase being restored reach the core on its input, never as an argument or a
    file. Wallets from earlier builds are sealed on the first unlock. Two limits: removing the
    phone's screen lock makes Android destroy the key, after which the phrases on the phone cannot
    be opened and each wallet is put back from its written phrase (Restore does this in place); and
    a phone with no screen lock gets encryption at rest but no guard, until a lock is set.

42. **Send, after the Ergo mobile wallet: ERG and several tokens in one payment.** `wallet send`
    takes further tokens as `--also-token ID:RAW` (repeatable) beside `--token`; all go to the payee
    in one box. Built unsigned from a copy of a mainnet wallet holding seven tokens and read back by
    the wallet's own request reader: 0.005 ERG and three tokens gave exactly those to the payee; all
    ERG less the fee with every token in full left no change box; the same with tokens kept is
    refused unless 0.001 ERG stays for the change box. The app's Send screen has an ERG row and a
    row per chosen token, each with what is available and a Max button (Max for ERG leaves the fee,
    and 0.001 ERG if any token stays behind); tokens are added from a list that opens in place. A
    scanned payment request (`…/payment-request?address=…&amount=…&description=…`, or `ergo:`) fills
    the recipient, the ERG amount and the purpose; the format was checked against the Ergo mobile
    wallet's parser. Scan sits in the bottom bar: scan first, then choose the paying wallet; a
    signing request goes to the Sign screen, so the wallet card no longer has a Sign button. A name a
    node reported is marked with an asterisk and explained once beneath the list. Seen on the Note 2:
    the screen, the token list, and Max. A payment of 0.01 ERG with two tokens (643 CHEPUR and 100
    SigRSV) was then sent from the Note 2 on mainnet: tx
    `0ddf5fb9…`, one payee box holding both
    tokens, in block 1917020 (public explorer API).

43. **The tip is chosen by work, not by height.** Before: `tachys tips` took the highest tip any peer
    pushed, and a header's height is whatever its maker wrote; ten headers at the release floor (a
    fifth of mainnet's real difficulty on 2026-11-14: floor 1.47e13, real 7.3e13) from enough network
    groups would have been agreed on while honest peers pushed the real tip. Worse, read off the same
    code: a header the REST node appended to the agreed chain needed only to link and to clear that
    floor, so one block at a fifth of the difficulty from one source could carry a false state root.
    Now (`crates/tachys-verify/src/tip.rs`): (1) pushed tips are tried heaviest first, up to three
    chains, and a chain is refused while a recent tip claiming more difficulty has been heard that is
    not on it; a heavier tip that is on the chain (an ancestor from before difficulty fell) or older
    than the tip-age limit is not a rival. (2) The floor remembers: the newest header of the last
    agreed chain (`agreed-tip.bin`) sets the least difficulty a header may claim, halved once at once
    and once more each time the elapsed time doubles past an epoch (1 + floor(log2(t / 4h16m + 1))
    halvings), which is looser than EIP-37's own limit allows the honest chain to fall. On mainnet a
    second sync raised the floor from 1.47e13 to 3.66e13, half the real difficulty. (3) A header
    added on top of the agreed chain must be the next height at the same difficulty, or at the first
    block of an epoch no less than half. (4) Chain files are written only when the verdict is Agreed
    (they used to be written before the verdict). Ten unit tests on real mainnet headers and altered
    copies (a forged chain with a quorum is refused once one honest tip is heard; with an honest
    quorum the real tip wins over a higher forged one). Live: mainnet and testnet syncs agree as
    before; a mainnet balance was proven after the node moved one block past the agreed tip
    (`docs/research/runs/2026-11-14-tip-by-work.txt`). What it does not do: with every connection in an
    attacker's hands and nothing remembered, the cost of a false tip is still ten headers at the
    release floor; with a tip remembered from the last day it is ten headers at an eighth to a half
    of real difficulty. Testnet's release floor is zero, so testnet proves nothing about forgery.

44. **Three outside reviews, checked against the code, and what changed (2026-11-15).** The tree was
    given, with no other context, to a fresh Claude session, to Antigravity and to Grok, with one
    question: how could someone using this wallet lose funds, leak a key, be shown a balance or a
    payment that is not real, or sign something other than what the screen showed. Every finding was
    checked by reading the code or running it before anything was changed. What held, and what was
    done: (a) **A fee paid in a token had no ceiling.** The core took the cheapest offer the node
    listed, up to the wallet's whole balance of that token, while the app's "at most" came from a
    separate lookup; a node that left the good offers out of the second list set the price. `--babel`
    now needs `--babel-max RAW` and nothing is signed above it; the app passes the figure it showed,
    and quotes only offers large enough to be used. (b) **A signing request counted only boxes at the
    wallet's address as "yours".** A box under a contract that the wallet's key can open (an offer it
    made) was listed under "others put in", so the line "net for you" could show dust while the
    signature emptied the offer. An input is now the wallet's when its spending condition, as the
    request states it, names one of the wallet's keys; the wallet's own record of a box is used only
    if its bytes hash to its id. (c) **One header from one source could become the tip.** A peer
    whose tip was an ancestor counted toward the quorum for whatever sat above it, so one peer
    pushing one block of its own, at the chain's difficulty, had the others' agreement; and the node
    asked for a proof could add three headers (a peer, twelve). Now the agreed tip is the newest
    header that a quorum of network groups have reached. Headers above it are kept for reading
    proofs and nothing more: a box proven only there is "seen", with no confirmations, and `accept`
    and the Receive screen wait for the peers to reach it. Incoming payments show their
    confirmations (a lower bound, counted from the first proof under an agreed tip), and a proof is
    read only against the newest four stored headers, so a balance is at most a few blocks old.
    What is taken away follows the same rule (found by a second pass of the first reviewer): a box is
    dropped, and a sent payment called confirmed or failed, only on a proof at or below the agreed
    tip.
    (d) **A heavier header from before a difficulty drop, replayed by one peer, blocked agreement for
    up to three hours.** The wallet now asks for the chain's ancestors down to that header's height
    (up to 128, each the parent of the last) and counts it as explained if it is among them. (e) **The
    spending policy guarded only `pay`**, counted a token payment as 0.001 ERG whatever its amount,
    left the fee out, read a missing log as nothing spent, and let two payments at once read the
    same total. With a policy file, every command that signs is now held to it
    (`crates/tachys-cli/src/policy.rs`, `docs/agents.md`): the limits apply to what the transaction
    takes out of the wallet, fee included; a token needs limits of its own; the log must exist, and
    the payment is written to it under a lock before it is signed; `wallet mnemonic` is refused. It
    binds only a caller that cannot read the wallet's directory: a program running as the wallet's
    own user can copy the wallet to a directory with no policy, so an agent has to run as another
    user and reach the wallet through a wrapper that allows `balance`, `pay` and `accept` alone.
    (f) **Any HTTP error from the node deleted a held payment**, which for an offline payment is the
    payee's only copy. A refused payment is now kept until a proof shows that it is in a block or
    that a box it spends is gone; after twenty refusals it is moved out of the queue into
    `given-up/`, not deleted. A payment carried over the peer protocol is dropped only on a refusal
    that the chain or its own signatures settle, not on a failed connection. (g) **The wallet file was
    readable by other users of the machine.** It is written for its owner alone, and so is a state
    directory the wallet creates. (h) **The release build** carried the build machine's home
    directory about 320 times in the core (the source paths in panic messages) and kept the adb test
    hooks in an activity any app can start. `android/build-core.sh` remaps the paths and fails if one
    is left; the hooks are in debug builds only. (i) Smaller: an id that was not hex could stop the
    core (it was sliced by bytes); success was read off the word "accepted" anywhere in the output,
    including a node's refusal; requests to a node had no read timeout (now 10 s to connect, 30 s to
    read); restore looked only at the first address (it now looks at twenty and keeps those up to
    the last that holds coins) and took a mistyped phrase as the key to an empty wallet (the word
    list and checksum are now checked; `--any-phrase` skips it); the phrase being typed on the
    restore screen could be captured; a token name a node reported was unmarked on the Sign screen
    (it now carries the asterisk and the start of its id); two quick taps could both start a send.
    **What the reviews got wrong:** `pack_interlinks` was said to mishandle repeated ids, and it
    matches the node's own `packInterlinks` (`NipopowAlgos.scala`), which counts over the whole
    vector; the extended public key was said to need a hardened child number, and its four zero
    bytes are what ergo-appkit writes; several quoted snippets are not in the tree; and a proof
    against an older stored header was rated as a way to pass off a spent receipt, which it is not,
    because a box that pays this wallet can be spent only by this wallet (it did allow a balance
    several blocks old). **Tests:** 12 on the tip rule and 9 in the core (the policy, the ownership
    rule, the phrase check, text from a node); on testnet, with a copy of a wallet and nothing
    broadcast: the policy's limits, the fee ceiling, file modes, a mistyped phrase, a node sending
    ids that are not hex, and a held payment against a node answering 500 and 400
    (`docs/research/runs/2026-11-15-review-fixes.txt`). On a phone (a Galaxy S5 on Android 11, 32-bit, testnet,
    driven over adb): a sync with the new tip rule; a receipt accepted with its block and "at least 3"
    confirmations; the restore screen refusing a screenshot; and the release build started with the
    test extras staying on mainnet with no wallet planted. **Not run:** the ownership rule against a
    real offer box; a held payment whose coins are gone; a peer pushing a block of its own against a
    live client; and, on a phone, a fee paid in a token, the Sign screen, and a mistyped phrase on
    the restore screen (it stops at the screen lock, which adb cannot give). **Not fixed:** the decimal
    places of a token not shipped with the app are still whatever a node reported; a malformed box
    proof can still stop the core (the proof verifier slices unchecked, and the phone build aborts
    on a panic); a held payment the node accepts and later drops is gone from the payee's phone;
    and `cargo audit` reports RUSTSEC-2026-0387 (timing in `crypto-bigint` 0.5.5), which comes with
    sigma-rust's `k256` and cannot be fixed from here.

45. **A fourth review, and two more read against the code (2026-11-15).** **Changed.** (1) A wallet
    file that is there but cannot be read (cut short, damaged) used to count as no wallet, so
    `wallet new` and `wallet restore` wrote a new one over it, seed phrase and all; it is now refused
    and left untouched. (2) `tachys tips` exits 1 when no tip is agreed on (it exited 0), and says
    Agreed only after the chain is on disk; chain files, a promised payment and the token names are
    written whole or not at all. The agent commands and the app read the exit code as well as the
    line. (3) An option's value that cannot be read (`--peers lots`), an option that does not exist
    (`--nanoergs`) and a `wallet` command that does not exist are refused; each used to be read as
    "not given" and run with a default. (4) A seed list is used only when named with `--seeds`; a
    `seeds-mainnet.txt` that happened to sit in the current directory used to replace the shipped
    list. (5) A proof is read only against a stored chain whose newest header is under three hours
    old, the limit a tip is already held to; `wallet receive` on a state directory left for days
    used to accept one. (6) Finding 39's rule called a payment failed when a box it spends was gone
    and the one box it watched was absent. A payee who had already spent that box made a confirmed
    payment read as failed, which invites paying twice. Every box the payment creates is now asked
    about; "failed" is said only when the payment pays change back to this wallet, that change is
    absent, and this wallet has not spent it; otherwise the answer is that the coins are spent and
    the proof cannot say by what. (7) Network groups: an IPv6 address counted as a group of its own,
    so one machine with a /64 could be a quorum; an IPv6 /32 is now one group. (8) At the chain's
    largest fall in difficulty, exactly half, the header's compact form rounds down, and a header
    added by one source was refused for claiming a hair under half; the rounding is allowed for.
    (9) The two test hooks left in release builds (`--tamper-for-control`, `TACHYS_NO_RESEND`) work
    on a private network only. (10) The three copies of the proof check are one, which catches a
    panic from a malformed proof where the build unwinds (the phone build still aborts).
    `tachys sync` and `check` print `proofs verdict:`, so their line cannot pass for the wallet's.
    (11) `cargo test --workspace` failed unoptimised (a vendored test overflowed its stack) though
    2e31413 said it passed; it passes now, and clippy is clean on the tachys crates. **Wrong in the
    reviews:** the sealed phrase's `authTag` and `cipherText` were said to be swapped; they are cut
    as ergo-wallet cuts them (finding 41), and changing it would break every sealed wallet. An upper
    limit on a rise in difficulty was asked for; a header that claims more work has had to do it.
    **Tests:** 21 in the core, among them a batch proof built locally and read back, with every byte
    of it altered in turn. **Run:** each refusal above by hand against a debug build, and one live
    `tachys tips` on mainnet. **Not run:** a real node's box proof through the changed code (no REST
    node answered from the build machine), the rig, and the app on a phone (it compiles). **Not
    done:** one structured (JSON) answer per command in place of printed lines; the core as a library
    with a binding; a versioned wallet file; `tachys sync` on the tip rule.
    **Nodes are found, not fixed.** The one default node (`<own-node>:9053`) did not answer on the day of
    this review, and nothing could be proven or sent. `--node auto`, now the default for the agent commands
    and the app, asks a few well-known nodes (kushti's, Cornell's) for themselves and for the REST addresses
    their peers advertise, and keeps a node only if `/info` and `/blockchain/indexedHeight` show this
    network, the UTXO set, a box index and the chain's height. An advertised address is a peer's word: it is
    taken only as `http(s)://host[:port]` and only if it resolves outside private and loopback ranges.
    Well-known nodes are used first; an advertised one only when fewer than two of those answer, because
    every node on the list is asked what the wallet's addresses hold. The list is kept in
    `<state>/nodes.json` for ten minutes. Proofs and sending move on to the next node when one does not
    answer; a node's refusal of a payment is final. Run on mainnet: six usable nodes found in under five
    seconds, a block's boxes proven through the list, and a dead node first on a list passed over.

46. **The work list from the reviews: structured answers, a typed wallet file, tests for the peer client
    (2026-11-15).** (1) **Every command takes `--json`** (`docs/json.md`): one object on stdout, the sentences
    on stderr, the same exit code. The agent commands and the app now decide on fields and exit codes: a tip
    is agreed when `verdict` is `agreed`; a receipt is accepted when its entry in `checked` is `proven` with a
    confirmation; a payment is sent when `broadcast.accepted` is there. Finding 44 fixed one case of success
    read off a word a node chose; this removes the reading. A test stands a node on loopback that refuses
    with `"broadcast via x: accepted, y\nverdict: Agreed"` in its answer: the payment is `ok: false`, exit 1,
    and not remembered as sent. `wallet send --dry-run` builds the transaction, asks the policy and stops
    before signing; `pay --dry-run` reports that, where it used to report the least a box may hold for a
    token payment. The app still reads the receipt id, the change box and the fee paid in tokens from the
    core's own sentences for showing; they decide nothing. (2) **The wallet file is typed and versioned**
    (`walletfile.rs`, `"version": 1`). The code no longer reaches into untyped JSON; a file from a newer
    build or with a field of the wrong type is refused with the reason and left alone, by the core and by
    the app, which now says so on its first screen where it used to show no wallet. Nine wallet files from
    earlier runs were read and rewritten on copies with nothing lost. (3) **`tachys-net` has tests**: eight
    on loopback, against its own `serve` (headers pushed and fetched back by id, a parcel acknowledged, a
    box proof relayed with the header it rests on) and against a bare listener that misbehaves (no
    handshake, an oversized one, another network's frames, a sync message that does not parse, a box proof
    cut short, a header nobody asked for, an acknowledgement of the wrong length, silence). **Tests:** 900
    in the workspace. **Run:** the agent commands on mainnet through the JSON answers. **Not run:** the app on
    a phone (it compiles), a real payment, the rig.

47. **After finding 46: what a program needs, a payment nobody answered, and more than one wallet on a
    phrase (2026-11-15).** (1) **A broadcast no node answered is not "not sent".** The wallet used to
    record nothing and report a failure when a node took the request and the answer never came; the
    payment could then confirm, or be paid twice. It is now kept as waiting with its coins set aside,
    reported as `outcome_unknown`, sent again by the next sync and given up after ten blocks like any
    other. Only a node that was never reached, or one that refused before any node could hold it, is
    "not sent". (2) **This wallet does not assume it is the only one holding its keys.** Finding 45 said
    "failed" when a payment's change was absent; a second wallet on the same phrase (Nautilus, for
    what this one cannot sign) can spend that change. "Failed" is no longer said from a proof: the
    outcome is "coins spent", with what a node reports of the transaction given as its word. A box gone
    that no payment of ours spent, or such an outcome, marks the wallet so that the next sync asks the
    nodes again what its addresses hold. (3) **No command ends the process.** Sixty-four exits became
    returned errors; `main` alone exits. (4) **The list of options is gathered from the source** by the
    build, not kept by hand. (5) **Recipes for agents** (`docs/agents.md`): `tachys recipes` names, for
    each thing a program wants, the one command to run; `setup`, `address`, `wait` (one call until a
    receipt is accepted or a payment settled) and `history` are new. (6) **The app reads no sentence of
    the core's**: every screen works from fields. Token counts are worded for none, one and many.
    **Run:** the four rig recipes, each PASS (`docs/research/runs/2026-11-15-rig-after-review.txt`); the phone
    build of the core on the Note 2 (Android 7.1.2) for `recipes`, `setup`, `tips --json`, `nodes`,
    `balance`: one JSON line on stdout, the linker warning on stderr, about 16 ms to start a command.
    The app was installed on the Note 2 over the one there and not driven. **Not run:** any screen of
    the app; a real payment; a broadcast lost in earnest. **In-process binding:** not taken up. Starting
    the core costs 16 ms on the oldest phone here against seconds of network, the child process is what
    contains a malformed proof (the phone build aborts on a panic), and the network, the JSON answer
    and the peer magic are still one per process.

48. **Proof that a payment confirmed; the wallet as a library; the last of the old ranking (2026-11-15).**
    (1) **A payment whose boxes are all gone can still be proven confirmed.** Finding 47 left such a payment
    as "coins spent", with a node's word for the rest. Now the block a node names is found on the stored
    chain, or reached from it by following parent ids back (each header must hash to the id the one above
    names, up to 5000 blocks), and the node's Merkle proof must lead from the transaction's id to that
    header's transactions root. A header reached that way is an ancestor of an agreed header, so no new trust
    is taken. `tachys included --tx` does it on its own; a sync does it for a payment it cannot otherwise
    settle, and once for any payment an earlier build left as "coins spent" or "spent elsewhere". No proof can
    show a transaction is absent, so "coins spent" remains for the rest. Run on testnet: the payment of
    finding 47's two-wallet run, 36 blocks back, proven in 4 requests and 31 KB, and its entry put right.
    (2) **The wallet is a library with one way in**, `tachys::call(args, input)`: the network, the answer and
    the peer protocol's magic are set by each call and nothing is left for the next; a password and a phrase
    are handed over as lines; nothing is written to the process's stdout. The agent commands call the other
    commands in the same process, where they used to run the program again. Calls are taken one at a time.
    This is what an in-process binding needs; none is made yet, because the phone build still aborts on a
    panic and a child process is what contains that. (3) **`tachys sync` and `check` judge proofs by the tip
    rule** (work, then a quorum of groups). A test holds the case the old ranking lost: four groups on a
    higher, lighter chain against three on the real one. (4) `tachys tips` on testnet agrees with no options
    (its defaults there are two peers and a quorum of two). (5) The password, the phrase and the key made
    from the password are wiped from memory when done with; what the signing library makes of them is its own
    to wipe. (6) **RUSTSEC-2026-0387 on the phone's processors.** The scalar operations that touch a secret in
    signing and key derivation (add, subtract, multiply, parse) were built for arm64 and 32-bit ARM as the
    phone build is and disassembled: every conditional branch in them and in what they call is a loop over a
    fixed count or inside memcpy; none depends on a value. Point multiplication is k256's own field code and
    was not looked at. (7) A receipt this wallet was paid and has since spent now gets an answer ("spent")
    where it got none. (8) The app: a Boxes page with consolidation, a Copy button on Receive, the logo as its
    icon (`android/make-icons.py`), and a payment line that no longer squeezes its neighbour into a tall gap.
    **Tests:** 908 in the workspace. **Run:** the four rig recipes again, each PASS; live payments on testnet
    and mainnet (`docs/research/runs/2026-11-15-live-payments.txt`); on the Note 2, Receive and History looked
    at and the Copy button pressed. **Not run:** Send, Sign, Restore and Boxes on a phone.

49. **The app's build brought up to date, and tried on Android 7 and Android 17 (2026-11-15).** Android Gradle
    plugin 8.5.2 to 9.5.1, Gradle 8.9 to 9.9.1, Kotlin 2.0.20 to 2.4.21 (it now comes with the Android plugin),
    Compose BOM 2024.09 to 2026.09, compiled against and targeting API 37. Two calls the newer libraries
    deprecate were replaced: the keyboard's autocorrect switch and the clipboard. `-PtachysIdSuffix=.test` builds
    a copy that installs beside the real app with its own wallets. **Run**, as such a copy holding a read-only
    wallet, on a Galaxy Note 2 (Android 7.1.2) and a Pixel 6 (Android 17, where the new target's behaviour
    applies), driven over adb: the forms take typed text; the wallet syncs (22 boxes proven), so the core
    still starts as a child process under the new target; Receive's Copy puts the address on the clipboard
    (read back on Android 7, shown by the system's own overlay on Android 17); the Boxes page lists the boxes;
    the back button steps Boxes, Details, wallets; the screens sit correctly under the status and navigation
    bars. **Not run:** anything that needs the screen lock (create, restore, send, sign, consolidate), which adb
    cannot give. One thing seen: text injected by adb in one long burst lost characters in a field, and in short
    bursts did not; a person typing or pasting was not tried.

50. **Six seats before publication, and what they found (2026-11-15).** The tree was read by six reviewers, none
    of them a person: three with the project's context and one question each (does it work, read blind and by
    running it; is what the documents say true; what will keeping it up take), two other vendors' models and one
    more of this one's with no context at all, each given only the public tree. All said: publish, after fixes.
    **Changed.** (1) **The tip rule let one heavy header stand on nine cheap ones.** `judge` allowed any change of
    difficulty at a height that claimed to open an epoch, and never checked that linked headers claimed
    consecutive heights; ranked by its tip's difficulty, such a chain looked as heavy as the real one and cost
    two or three blocks of work, not ten. Heights must now be consecutive and a change of difficulty within the
    chain's own limits (half to half again). Shown by a test that fails without the change; no forged chain was
    run against a live client. (2) **Only confirmed boxes are the balance, and only they are spent.** A box
    proven only in a block one node had shown was counted, reported under `proven: true`, and spendable. It is
    now tracked and shown apart. A box confirmed on an earlier sync is no longer relabelled "seen" by a later
    proof above the agreed tip. (3) **`accept` said `ok: true` and exited 1**, never said what the receipt's box
    held, and accepted the same box twice. `ok` now follows the exit code on every agent command, and the
    answer carries the box's amount, its tokens and `first_seen`. (4) **`balance` could not see a plain payment**:
    it proved the boxes the wallet already knew and never asked what its addresses hold, so a deposit made
    without a receipt showed as nothing, under `proven: true`; with a dead node it said the same. It asks now,
    and fails if no node answers. (5) **"Not included: you may pay again" could pay twice**: the payment given up
    on is still valid. The wallet's next payment now always spends one of its coins, so only one of the two can
    confirm; and a payment given up on whose coins then go is settled by a proof that it is in the chain. (6) A
    payment is written down as waiting before any node is sent it, and put back on a definite refusal: a stop in
    between used to leave its coins looking free. (7) A payee's copy of an offline payment was deleted when a
    node took it; it is kept until a proof shows it in a block. (8) A mistyped `--network` meant mainnet; it is
    refused. (9) Agent answers carry `v` and, when refused, a `code` to branch on; a slip caught before the
    command runs still answers in JSON. (10) The documents said more than the code in a score of places, most of
    them about what an agent may rely on (a policy "it cannot change", "every box proven", "you may pay again",
    jitter and backoff that were never built); each is corrected. (11) For whoever keeps this up: `SECURITY.md`, an
    issue template that warns against pasting a wallet file, `docs/maintaining.md`, `tachys version` with the
    checkpoint's age (also in every `tips` answer, with a warning past sixty days), the accepted advisory written
    down, a pinned toolchain and a weekly run in CI. (12) The project's own node address, wallet addresses and the
    screenshots are out of the tree, and box and transaction ids in the logs are cut short. **Wrong in the
    reviews:** that `File::lock` does not exist and the tree does not compile (it is in the standard library from
    1.89, now declared); a run log that is not there; the node address "on line 1" of the seed lists. **Not
    changed, and said in the roadmap:** a node always a block ahead settles nothing until a sync lands on an
    agreed block; testnet has no floor to speak of; a restored wallet empty at all twenty addresses keeps only
    the first; nodes are asked over plain HTTP; a found node's name is resolved again on each request.
    **Tests:** 912 in the workspace. **Run:** after the changes, `balance`, `accept` and `tips` on mainnet and
    testnet; the four rig recipes, each PASS; and on testnet a payment through the changed path: paid, the payee's
    `accept` refused with `not_yet`, its `wait` returned the receipt's amount with `first_seen`, and the payer's
    `wait --tx --confirmations 2` returned at two. **Not run:** a forged chain against a live client; the app on
    a phone since these changes (it compiles).

51. **A carrier sends a node only bytes that are the transaction it checked (2026-11-16).** `outbox --peer` read
    a held payment's stored bytes into a transaction, announced that transaction's id, proved its inputs and
    verified its spending proofs, and then sent the node the stored bytes, never asking whether those bytes are
    what the transaction serialises to. They need not be: the same payment with one byte after its end reads as
    the same transaction with the same id, passed every check, and would have gone to the node as written. The
    stored bytes are now compared with the transaction's own serialisation before any other check; a payment
    that differs is not sent and is counted under `refused`. No chain and no signature settles such a file, so
    it is not deleted: it is moved out of the queue into `given-up/`, as a payment refused twenty times over
    REST is. **Not changed:** `serve --accept-parcels` still takes such a parcel at the door (it is stopped at
    submission); `outbox --rest` sends `tx_json`, which is not compared with `tx_bytes`, and leaves the judging
    to the node. **Tests:** 913 in the workspace; the new one writes a payment offline, adds a byte to its
    stored bytes, and finds it set aside unsent while the payment as written passes on to the checks that need
    a chain. It fails without the change. **Run:** nothing beyond the tests. **Not run:** the store-and-forward
    recipe on the rig since this change; and no node was ever sent such bytes, so what a node does with them
    (refuse, penalise the peer, or take them) is not known here.

52. **A malformed box proof is refused before it reaches the verifier (2026-11-19).** The roadmap said a malformed
    proof "can still stop the core where the build aborts on a panic (the phone build)". Measured, it was worse
    than that. The verifier (`ergo_avltree_rust` 0.1.1, a crates.io dependency, not ours to change) indexes the
    proof without checking its length and unwraps an empty stack: of 350,000 proofs made by mutating an honest one
    (bit flips, bytes changed, inserted, removed, cut short) and random bytes, about 290,000 made it panic, at eight
    places in `reconstruct_tree` and one in the direction bits. `catch_unwind` caught those in the command-line
    build and nothing caught them in the phone build. And a proof nested 100,000 levels deep (3.4 MB, 6.8 MB as the
    node's hex answer, under what a REST answer may be) overflowed the stack when it was labelled, which no
    `catch_unwind` stops: the command-line `tachys wallet receive`, given that answer by a node, aborted ("thread
    'main' has overflowed its stack"). Any node a wallet asks could end it. **Changed.** `proofs::packed_tree` walks
    the packed tree as the verifier does, with every bound checked, and returns where it ends and how deep it is; a
    proof it cannot walk is no proof, and so is one deeper than the root's height byte and two (an honest proof's
    tree is never deeper than the height and one: seen for trees of 1 to 20,000 boxes). The direction bits after
    the tree are padded with zero bytes enough for every lookup, which gives a node nothing it could not have sent.
    The `catch_unwind` stays for what the walk does not foresee. Both proof paths (REST and the peer protocol) go
    through it. **Tests:** `a_malformed_proof_is_refused_without_a_panic` (120,000 mutated and random proofs
    against the verifier with no `catch_unwind`), `an_honest_proof_from_a_large_tree_is_read_and_its_direction_bits_cannot_be_bent`,
    `a_proof_nested_deeper_than_its_root_says_is_refused_before_it_is_labelled`, and in `tests/cli.rs`
    `a_node_that_answers_with_a_proof_nested_too_deep_is_refused_and_the_wallet_carries_on`, which runs the built
    binary against a node on this machine. The first two fail without the walk (a panic in the verifier); the last
    aborts the binary without it. **Run:** a mainnet proof (1,734 B, height 1920676) read through the walk
    (`runs/2026-11-19-proof-walk-mainnet.txt`); and, by hand, mutated headers (100,000), NiPoPoW proofs (3,000) and
    random box and transaction bytes (100,000 each) through their decoders, with no panic. **Not run:** the phone
    build, where any panic still ends the core (this is a fuzz of 120,000 proofs and one deep shape, not a proof that
    none panics); a proof of a box that is there, from mainnet (one of absence was read); mutation of real boxes and
    transactions (random bytes reach little of those decoders; see finding 57); a fuzzer guided by coverage. The
    counts from the first measurement (350,000 proofs, about 290,000 panics, nine places) and the hand runs over
    headers and NiPoPoW proofs have no log; the tests keep 120,000 proofs and six tree sizes (1 to 20,000 boxes).

53. **A forged chain, run against a live client (2026-11-19).** The roadmap's second open item said a false tip
    costs about ten headers at the floor when every connection is an attacker's, and that no forged chain had been
    run against a live client. Now one is, in a test: headers are mined in the test with real Autolykos solutions at
    a chosen difficulty above a checkpoint made for the test (its difficulty 64, the divisor 4, so a floor of 16 that
    can be mined in seconds), stored in a state directory of their own, and served by the built `tachys serve` to the
    built `tachys tips` over the peer protocol on this machine. What it shows, each with a control that agrees with
    the same forger so that a refusal is not a forger that never answered: a chain below the floor is refused (its
    tip is put aside unheard); the same chain at the floor is agreed on; a chain whose tip claims eight times the
    work of the headers under it is refused (`UnsteadyDifficulty`); given an honest peer and a forger whose chain is
    longer and higher but lighter, the client agrees on the honest tip; and a wallet that has agreed on a tip before
    holds a later chain to half of it (32 here) and refuses the forger, while a wallet that never has takes it. Then
    what a false tip is worth: the forger keeps a state tree of its own with one box in it paying the victim
    (1,000 ERG), mines its root into every header, and answers the victim's proof request from it. A wallet that
    has never agreed on a tip reports that box **proven, under an agreed tip, with a confirmation**. That test holds
    the gap in place, so that closing it shows. Nothing changed in the wallet. **Tests:** `tests/forged_chain.rs`,
    five, no network beyond this machine. **Run:** the tests. **Not run:** anything at mainnet's floor (what it costs
    there is arithmetic on the checkpoint's difficulty, not measured); a forger that also lies over REST to a wallet
    that has agreed on a tip before (the remembered floor should stop it at `tips`, as the test shows, but the
    whole path was not run); the phone app.

54. **A payee facing a dishonest payer: what the wallet says when a payment it was shown dies (2026-11-20).** The
    roadmap listed "a double-spent receipt" as a rig test not yet run. `rig/dishonest-payer.sh` runs it: the cheat
    is a second copy of the payer's wallet (the same phrase in another state directory) that spends the same coin
    elsewhere, once before the payment reaches a block, and once after it has a confirmation, on a longer branch
    mined while the payee's node is cut off, then joined. **What held:** neither receipt was ever accepted once
    its payment was dead. **What was wrong.** (1) The payee held the signed payment (`wallet promise`); its own
    `outbox` proved the coin gone ("input … is not an unspent box at height 73; dropped") and deleted it, but the
    promised box stayed `expected`, so `accept` and `wait --receipt` would answer `not_yet` for ever: the wallet had
    the answer and threw it away (seen on the rig). (2) A box confirmed and then taken away by a reorganisation was
    reported "gone: spent (not by a payment of this wallet)", which tells a payee another wallet of its phrase moved
    its money (shown by the test below against the binary from before the change). (3) Had that box come back,
    it would have been reported `added`, so `first_seen` would have been true a second time and a payee doing as
    `docs/agents.md` says would have counted one payment twice (read from the code). (4) For a private network the
    wallet assumed mainnet's epoch of 128 blocks; the rig's devnet retargets every 16, and an honest retarget there
    was refused as `UnsteadyDifficulty`. With 16 the refusal still came once in a later run (height 133, with one
    miner at a time): the devnet's retargeting is not bounded as mainnet's is, and the payee's next sync, a block
    on, agreed. **Changed.** When `outbox` drops a held payment for good, over REST or
    the peer protocol, for any reason but "already on chain", the boxes it promised leave `expect` and are kept in
    the wallet file's `void`; asked about, one is `void`, and `accept` answers `code: "failed"` (so `wait` stops). A
    box records the header it was confirmed under (`confirmed_in`); if it is gone and the agreed chain has another
    header at that height, it is `undone`, kept in `undone`, and `accept` answers `not_yet` with the reason; proven
    again, it is not `added`. That judgement needs the header at that height in the stored chain (ten to sixteen
    headers), so a deeper reorganisation still reads as `spent`. A network file may give `epoch_length`. Every rig
    recipe's network file now says 16. `docs/json.md` and `docs/agents.md` describe the two states. **Not
    changed:** a payee that has only a box id still cannot tell a double-spent receipt from a late one; `wait`
    answers `not_yet` until it times out. **Tests:**
    `a_promised_box_whose_payment_can_never_confirm_is_void_not_expected_for_ever` and
    `a_box_whose_confirming_block_left_the_chain_is_undone_not_spent_and_is_the_same_payment_if_it_comes_back`
    (`tests/cli.rs`, a node on this machine that proves from a state tree it holds); both fail against the binary
    from before the change. 932 in the workspace. **Run:** the recipe on the rig, twice with the change
    (`runs/2026-11-20-rig-dishonest-payer.txt`): part 1 went `expected`, then `void` once the payee's outbox
    proved the coin gone; part 2 reorganised in one run, 60 blocks deep because the second node had stopped
    following the first well before the split, and the payee's answer was the fallback, `spent`; in the other the
    nodes did not reconnect and nothing was reorganised. **Not run:** a shallow reorganisation on the rig, where
    `undone` would show (the rig switches a JVM node's mining only by relaunching it, and its solver mines only at
    difficulty 1); `accept` and `wait` themselves on the rig (they need a quorum of network groups the rig does not
    have; the recipe reads `wallet receive`, which `accept` reads); the phone app; the other four recipes since
    their network files changed.

55. **A first run links to the checkpoint; the forged-chain gap of finding 53 is closed by cost (2026-11-20).** A
    wallet that had never agreed on a tip took ten headers at the release floor (about two and a half mainnet blocks
    of work), and finding 53 showed that buys a box of 1,000 ERG that never existed reported `proven`. **Changed.**
    A first run (no tip remembered) now links the agreed chain back to the release's checkpoint: every header
    between is fetched and checked for work, floor and clock, and as a step the difficulty rule allows from the one
    before (the next height, its parent, the same difficulty or, at an epoch's first block, half to one and a half
    times it); and the tip must be at least as high as half the chain's pace since the checkpoint implies. A forger
    must now mine every header from the checkpoint to such a height, falling at most by half an epoch and never below
    the floor: with a checkpoint nine days old that is over 3,200 headers, all but the first 128 at no less than a
    quarter of the checkpoint's difficulty, roughly 800 mainnet blocks of work, or more than a day of the whole
    network's; with a checkpoint a day old, about 360 headers and four hours. The price grows with the checkpoint's
    age, as the honest download does (arithmetic on the release's floor, not measured). Headers are fetched forward over the peer
    protocol (`tachys_net::sync_forward`: offer a header, take the up to 400 ids announced after it, request them
    in one message), not one per round trip. `tachys serve` answers such a request for what it holds, and a wallet
    run with `tips --keep-chain` keeps and serves the chain back to the checkpoint, extended each run, so wallets
    still bring each other up on a first run. A wallet that agreed on a tip before this change keeps its remembered
    floor and is not made to link. Found on testnet and fixed in passing: a node announces each new block by its id,
    and forward sync took one such announcement for the continuation; it now keeps only headers that are the child of
    the one before. **Not changed:** what a first run costs: 1.7 MB and 15 s of linking (25 s in all) on mainnet
    with a nine-day checkpoint, 3.7 MB and 3 min 45 s on testnet from one slow peer; more as a release's checkpoint
    ages (about 0.2 MB and 1.8 s a day of age on mainnet). The review round (finding 59) changed how this runs. **Tests:**
    `tests/forged_chain.rs`, six: the floor chain of finding 53 is now refused on a first run ("must link the
    chain to the release checkpoint"), and so its fake payment is not proven; a forger that steps down within the
    rule but has too few headers for the time since the checkpoint is refused ("half the height"); one that mines
    them all is agreed on (the price is paid, and the test says so); the earlier refusals still hold. **Run:**
    first runs on mainnet and testnet, a second run on mainnet, and the rig (`runs/2026-11-20-first-run-linkage.txt`);
    the phone's first sync on the Note 2 linked to the testnet checkpoint (finding 58). **Not run:** a forger with real
    work on any public network; a phone first run on mainnet.

56. **A receipt known only by its box id is told late from double-spent (2026-11-20).** Finding 54 left this open:
    from a box id alone, "not on chain yet" and "never will be" look the same, and `wait` answered `not_yet` until it
    timed out. A box's id is a hash over its payment's id, which is a hash over the payment without its signatures,
    so a node's pool can be asked for the payment and its body checked against the box id; its signatures must be
    checked as well (as built here they were not: finding 59). **Changed.** `wallet receive --pools`
    asks the nodes for a payment not yet in a block that makes a box asked about
    (`/transactions/unconfirmed/outputs/byBoxId`, then the payment by its id), takes it only if, as read, it makes
    that box id, and holds it as `wallet promise` does. A wallet's sync now also proves the coins of every payment it
    holds for itself: one whose coin is gone, with none of its boxes there, at or below the agreed tip, is dead; what
    it promised is `void` and it is put aside, with no `outbox` run needed. `accept` passes `--pools`, and its answer
    carries `receipt.pending`: `true`, the payment is held and its coins unspent; `false`, no node asked holds one.
    **Not changed:** a payment dropped from every pool before it is first asked about cannot be told from one never
    sent. The review round (finding 59) found three faults in this and changed it. **Tests:** `a_receipt_known_only_by_its_box_id_is_told_late_or_double_spent_by_the_payment_a_node_holds_for_it`
    (no pool: `absent`; a pool and the coin unspent: `expected`, held; the coin spent: `void`, put aside, by the sync
    alone); the outbox test of finding 54 now shows the coin unspent first. **Run:** on mainnet, an output of a
    payment in a node's pool asked about with `--pools`: fetched, read, its box id matched, and not held because it
    pays another wallet. **Not run:** a double spend in a public pool; `accept` itself against one.

57. **Bytes from nodes and peers fuzzed from seeds made in the tests; two leftovers of finding 51; a restored wallet
    looks again (2026-11-20).** (1) Open item 12 said only box proofs had been fuzzed with any depth. Mutated from ones the wallet makes in the tests (bit
    flips, bytes set, inserted, removed, repeated, set to 0, 0x7f, 0x80, 0xff): 100,000 signed transactions, 100,000
    of their boxes and 100,000 signing requests through the signing library's decoders, none panicked; the vendored
    peer codec's inventory, modifiers and sync messages (synthetic seeds), 300,000 mutated and 100,000 random, and the
    handshake by random bytes, none panicked; 600
    mutated signing requests through the built `tachys wallet request`, none crashed (221 still read as requests and
    were shown). Nothing changed in the code for these; tests keep a share of each. (2) `serve --accept-parcels`
    now refuses at the door a parcel whose bytes are not its transaction's own serialisation, and `outbox --rest`
    sends the node JSON written from the checked bytes, never the stored `tx_json`; bytes that are not their own
    serialisation are set aside unsent. (3) A restored wallet that found all twenty addresses empty kept the first
    only, and a payment made later to another went unseen (open item 7). A restored wallet now looks over all twenty
    again whenever it reconciles (`status --reconcile`, or a sync after a sign that another wallet of the phrase is at
    work) and keeps any up to the last that holds a box, never fewer than before. (4) The store-and-forward recipe
    failed once: the node was a block past the carrier's agreed tip, so the carrier, as built, kept the bad-input
    parcel ("could not be checked") where the recipe wanted a refusal at once; the recipe now syncs and asks again.
    The JSON of REST answers was not fuzzed. **Tests:** `a_mutated_transaction_box_or_signing_request_is_refused_without_a_panic`,
    `a_mutated_signing_request_never_crashes_the_wallet`, `a_mutated_peer_message_is_refused_without_a_panic`,
    `a_carried_payment_goes_to_a_node_as_its_bytes_say_and_padded_bytes_are_turned_away_at_the_door`,
    `a_restored_wallet_looks_over_all_twenty_addresses_again_when_it_reconciles`. **Run:** the rig recipes
    (`runs/2026-11-20-first-run-linkage.txt`, which records store-forward passing after the fix). **Not run:** a coverage-guided fuzzer; the phone build's decoders
    on the phone.

58. **The screens on the Note 2, and three things found there (2026-11-20).** Open item 6 asked for Send, Sign,
    Restore and consolidation to be run on a phone after the last changes. All four were, on the Galaxy Note 2 over
    adb on testnet, with Receive, Copy and the receipt check (`runs/2026-11-20-note2-screens.txt`); the payee's side
    of each payment was proven from the command line. **Found and changed.** (1) A signing request that arrives while
    the app is syncing, which it does as it opens, was dropped and the screen said "Reading…" for ever; it is now
    read once the app is free. (2) With every box seen only in a block one node had shown (the one testnet node
    mines and is a block past its peers: open item 9, met in practice), the card said "0 ERG · no boxes yet"; it now
    shows the unconfirmed amount apart. (3) At the operator's request, the New, Restore and Read-only forms have a
    way back to the three choices (a line at the top, and the phone's back button), not from the words to write down.
    **Seen, not changed:** the testnet node listed none of the twenty addresses as holding a box when the first held
    1000.41 ERG, so the restored wallet's first sync proved nothing (a node can hide a box; it cannot invent one);
    the phone restarted once during the first restore, cause not known. **Tests:** none for the app's screens; the
    runs are the evidence. **Not run:** the release build; mainnet on the phone; the camera; the Pixel 6.

59. **Six seats over findings 51 to 58 before publication, and what they found (2026-11-20).** The working tree, cleaned
    of wallet state and private files, was read by three seats with the project's context and one question each
    (Derivation: does the changed code work, read before the findings and run; Fidelity: do the documents say more
    than the code and logs; Maintainer: would a maintainer take it, and what will it cost to keep), one Claude with no
    context, and two other vendors' models (Grok, Gemini) given only the tree. None is a person. The outside seats saw
    the fixes for two weaknesses of the released v0.0.1 before any release carries them, by the operator's ruling
    that material about to be made public may be checked by outside models first. No seat found a way to make a false
    payment accepted or a false chain agreed. **Found, confirmed against the code, and changed.** (1) **A node could
    make a real payment read `failed`.** A payment's id does not cover its signatures, so `--pools` could be handed
    the true body with broken proofs; the outbox then failed the proofs and voided the receipt (no-context seat;
    Fidelity confirmed the id with a probe). A payment from a pool is now held only if every coin it spends is proven
    unspent and its spending proofs verify against them (`proofs::verifies`, shared with the carrier's check). (2)
    **An honest chained payment was called void**: a coin made by a payment not yet in a block is in no box, like a
    spent one (no-context). A coin is now taken for gone only if this wallet saw it unspent before (`coins_seen`, kept
    with the held payment); the outbox keeps such a payment for the sync to judge. (3) **`--keep-chain` fetched the
    whole chain from the checkpoint again** whenever fewer blocks than the agreed chain is long had come since the last
    run (Derivation, by running it; Maintainer; no-context; Gemini). It starts from the kept chain now. (4) **A peer
    could hold a first run for hours** by answering each round just in time (Derivation, no-context): a peer has five
    minutes, the whole link fifteen; duplicate ids no longer stall a round. (5) **A failed first link was thrown away**
    and began again from the checkpoint (Maintainer): what linked is kept in `linking.bin` and the next try goes on
    from it. (6) **`outbox --rest` judged "in a block" by the first output only**, and could void a payee's box from a
    payment that confirmed (Derivation, Gemini): all outputs are asked about. (7) **An undone box read `absent` when
    asked again** (Gemini): it stays `undone`. (8) **A void payment whose coins came back** (what spent one was itself
    undone) stayed void and unsent (Grok): it is held again and its boxes expected. Before a payment is called void it
    is also asked to be proven in the chain (Gemini: a payment that confirmed and whose box was then spent looks the
    same). (9) `--pools` held the wallet's own pending payments (Derivation): skipped. `receipt.pending: false` was
    given when no node answered (Maintainer, Fidelity): `null` then, from a new `pools` field. `void` had two shapes
    and was overwritten per payment (Maintainer, Fidelity): one shape, pushed. (10) A served chain could have a gap
    (Maintainer): the kept part is served only if it joins the agreed chain. Refusals of a first run carry `code`
    (`not_linked`, `below_pace`), the link reports `linked {from_height, headers, bytes, ms}`, and `outbox` counts
    `unchecked` (Maintainer). A serving wallet answers up to 4,096 messages on one connection (Derivation: 256 capped
    it at about 51,000 headers). (11) In the app: a request scanned after a refused one was never read (Gemini); the
    back button left the words to write down although the new comment said it could not (Derivation, Maintainer,
    Grok); the two notes on unconfirmed coins said different things (Maintainer, Fidelity). (12) Documents: the
    README still said a false first tip costs ten headers and that a malformed proof can take the core down;
    `good-neighbour.md` still said one sync message per connection, which a first run now breaks (Maintainer: its
    new rule and the node source it rests on are now written there, with the node behaviour the code assumes);
    `maintaining.md` now gives the cost of a first run per day of the checkpoint's age and says thirty days is
    better than sixty; findings 52, 55, 56 and 57 said more than was shown (a fuzz called "any build", "real seeds",
    "without trusting the node", a cost true only for a nine-day checkpoint) and are put right; `json.md` and
    `agents.md` now describe linking, `--keep-chain`, `epoch_length`, `pools`, the void rule and the deep-reorganisation
    case. **Not changed, and said:** `undone` keys on the height a box was first proven at and is not refreshed
    (Derivation, no-context, Grok: a short reorganisation at that height, then a spend by another wallet of the
    phrase, reads `undone`); `void` and `undone` keep the last 64; wallet files written by this build lose `void`,
    `undone`, `confirmed_in` and `coins_seen` if an older build rewrites them; a first-run wallet that can reach only
    serving wallets of the previous release cannot link (they do not answer a sync message); a wallet that agreed on a
    tip before finding 55 is never made to link; the pace check rests on the device's clock; `wallet.json` is written
    by `outbox` and a sync without a lock (Maintainer). The Miller prototype (`tachys-verify/src/miller.rs`) is not
    part of this work, has no finding, and its header cites a file outside the tree (Maintainer, Fidelity): left to
    the operator. **Tests:** `a_wallet_that_keeps_the_chain_does_not_fetch_it_again_from_the_checkpoint`;
    `a_held_payment_whose_coin_was_never_seen_is_not_called_void` (with a coin that comes back); the pool test now
    hands over a payment with one spending-proof byte changed and finds it not held; the undone test asks twice; the
    forged-chain fixtures are written as `tips --keep-chain` leaves them. 941 in the workspace; one, in the vendored
    codec (`concurrent_readers_over_budget_deadlock_without_slot_pool`), fails on a loaded machine and passes alone.
    **Run:** after the changes, a first run on mainnet (6,141 headers, 1.78 MB, 18 s) and a second with
    `--keep-chain` that fetched nothing (`runs/2026-11-20-first-run-linkage.txt`); on the rig, light-overlay,
    offline-payee and store-forward PASS (the last two after they learned to ask again while a funding box is only
    "seen", which is item 6 of the roadmap meeting the rig's timing). **Not run:** the phone after these changes (it
    was not reachable; it ran before them: finding 58), and so not the app's three changes of this round; the
    dishonest-payer recipe after them; light-wallet after them.

    **Second round** (one no-context Claude over the fixed tree, as the outside seats read a text once). It found the
    fixes for pool payments, the agreed-chain bounds, `undone` and serving sound, and four faults in the rest, each
    confirmed against the code and changed. (a) A coin was written down as seen without the height it was seen at, so
    a node a block behind, where the coin is not made yet, could make it look gone; and the outbox, judging that, deleted
    what may be the payee's only copy. The height is kept with each coin, a proof from below it settles nothing, and the
    outbox no longer judges a payment held for the wallet dead at all: it keeps it (or, if its signatures fail, puts it
    aside, never deletes it) and leaves its fate to the sync. (b) `serve --accept-parcels` wrote the sender's JSON as
    sent, over any payment already held: a peer could replace a good copy with the same payment and broken signatures,
    or write its own `coins_seen` and `tx_id`. It writes only the id read from the bytes and the bytes, and never over a
    file already there; the sync reads a payment's id from its bytes. (c) A first link that resumed and ran short went
    back to the checkpoint and saved less than it had: it goes back only when what it had is off the chain. (d) A
    payment held for the wallet was put aside after twenty refusals, as a chained one can be, and never sent again: it is
    not, now. Also: `status` asks again about undone boxes; a serving wallet gives one peer five minutes at most.
    **Tests:** the chained-payment test asks a node a block behind and finds the payment not void; the door test finds
    only `tx_id` and `tx_bytes` in what was written; the outbox test finds the payment kept by the outbox and voided by
    the sync, set aside, not deleted. 941 in the workspace; two of the vendored codec's concurrency tests
    (`concurrent_readers_over_budget_*`) fail on a loaded machine and pass alone. **Run:** a first run on mainnet after
    these changes (6,165 headers, 1.80 MB, 19 s). **Not run:** the rig after the second round's changes; the phone after
    either round.

60. **Tokens in the payments log that cannot be read stopped nothing; the oldest Rust and the app are built in CI
    (2026-11-23).** (1) The daily limit is counted from `payments.log`, and a line of it that cannot be read is a
    refusal: so the policy says, and so it was for the time and the nanoERG of an entry. Not for its tokens: an amount
    that was not a whole number counted as nothing, an entry with no id was counted under no token, and `tokens` that
    was not a list was passed over, so a damaged entry made the day's total for a token smaller than it was and a
    payment over the daily limit for that token could pass. Found by reading, not by a payment that got through: the
    wallet writes these lines itself, and no log it wrote is known to have held one. Now `tokens` that is there and is
    not a list, or an entry of it without a text `id` and a whole `amount`, is a line that cannot be read, and nothing
    is signed (ERG alone included) until the owner has looked at the log. An entry with no `tokens`, or `null`, counts
    for none, as before. (2) The crates say `rust-version = "1.89"` and the README says "1.89 or newer"; CI built
    with 1.98.1 only. A second job checks the three crates with 1.89. (3) CI never built the app. A third job runs
    `./gradlew assembleDebug`, without the core in it. (4) The Linux program of v0.0.1 was built on the maintainer's
    machine, and its checksum said only that a download was what had been uploaded. A tag now starts a workflow
    (`.github/workflows/release.yml`, `build-linux.sh`) that runs the wallet's tests, builds the program from the
    tagged commit, refuses a tag that is not the program's version or a checkpoint a week old, attests the program to
    the commit and workflow, and opens a draft release; the APKs are still built and signed by the maintainer, whose
    key stays off GitHub, and the maintainer publishes the draft (`docs/maintaining.md`). The version is 0.0.2. **Tests:**
    `a_log_whose_tokens_cannot_be_read_stops_payments_and_is_not_a_day_with_none_spent`. 990 in the workspace, all
    passing in one run of three; in the other two a third of the vendored codec's timing tests,
    `read_frame_body_steady_slow_sender_survives_many_deadlines`, failed (once beside the two `concurrent_readers_over_budget_*`
    while other builds ran, once on an idle machine), before and apart from this change: alone it passed four times
    of four. Clippy clean. **Run:** `cargo +1.89 check
    --locked -p tachys -p tachys-verify -p tachys-net --all-targets` on the build machine: clean;
    `./gradlew --offline assembleDebug` there (JDK 21): both APKs built. `./build-linux.sh` there: 11,382,936 bytes, asks for glibc 2.34, no build-machine path. **Not run:** the release
    workflow (it runs first on the tag for v0.0.2: the attestation and the draft release are untried until then);
    either new job on GitHub (the
    runner must fetch the SDK platform the app compiles against; if it cannot, the job fails and says so); the app
    itself, which this does not change.

61. **`wallet send` and the sync split into their steps; the app held to the core's answers; fuzz targets
    (2026-11-23).** Three things the roadmap listed as owed, none of which changes what the wallet does. (1)
    `cmd_send` was 360 lines and `cmd_sync` 370, each one function with everything in scope. They are now 55 and 105,
    and their steps are functions: for a payment, what is asked for (`wanted`), one builder for each kind
    (`payment_built`, `babel_paid_built`, `consolidation_built`, `burn_built`, `offer_built`), the coin of a
    payment given up (`with_a_released_coin`), what the transaction takes out of the wallet (`leaves_wallet`: the
    numbers the spending policy is held to, now a function of the transaction alone, with nothing of the command line
    or the wallet file in it) and what is done with the signature (`hand_over`); for a sync, `take_from_pools`,
    `listed_at`, `proof_from`, `settle_sent`, `settle_held` and `settle_boxes`. The lines were moved as they were, by
    a script working from line numbers, and changed only where a value that had been owned is now borrowed; the order
    of every step, refusal and write is the one before. One thing moved in time: the lists of void and undone boxes
    are taken out of the wallet before the wallet's own payments are settled instead of after, and nothing between
    reads them. (2) The app read the core's JSON in the middle of its one source file, and nothing but a phone showed
    a field renamed. What it decides a payment's outcome, a tip, a restore, a derived address and a wrong password on
    is now in `Answers.kt`, with nothing of Android in it, and tested on the build machine against six answers kept in
    `vectors/app/`; the core's tests make each of those answers again and fail if its fields or their types differ. (3)
    Four fuzz targets guided by coverage (`fuzz/`, `docs/maintaining.md`), which finding 57 listed as not run: box
    proofs through the wallet's own reader with no `catch_unwind`, peer messages, the signing library's decoders, and
    a pushed header with its proof of work. (4) `refresh-anchors.sh` does the first step of a release: for each network
    it takes the header a day of blocks below the lowest height its nodes give, and writes it only if two nodes give
    the same id and the same header (or, for a network with one node to ask, as testnet has, only when told to). It
    commits nothing. **Tests:** `what_leaves_the_wallet_is_what_its_boxes_put_in_less_what_comes_back`,
    `only_the_offer_box_a_token_fee_puts_back_is_not_a_payee` (both on `leaves_wallet` directly, with no wallet and
    no node), `the_answers_the_app_reads_keep_the_fields_and_types_of_the_ones_it_is_tested_on`, and the app's eight
    in `AnswersTest.kt`. The 150 tests the three crates had before pass unchanged over the split code.
    Clippy clean; `cargo +1.89 check` clean. **Run:** `./gradlew testDebugUnitTest assembleDebug`: 8 of 8, both APKs
    built. Each fuzz target for 100 s from its seed on the build machine (box proofs 7.0 million runs, peer messages
    4.0 million, signed bytes 1.6 million, headers 0.5 million): no panic, and no proof accepted that says other than
    the honest one. On the rig, one recipe at a time with nothing else running (`runs/2026-11-23-rig-after-split.txt`):
    light-wallet, light-overlay and offline-payee PASS; store-forward FAIL and then PASS, the failure being the
    recipe's own (it looked for "(added)" in the last of several tries, when the box had been added on an earlier one
    and was proven on the last: it now looks for "proven unspent"); dishonest-payer INCONCLUSIVE twice, because the
    nodes did not reorganise when joined again, which the roadmap names as the rig's fault: its part 1 ran through and
    its part 2 says nothing either way. `./refresh-anchors.sh --check`: both mainnet nodes gave the same id at height 1922241 and headers that differ only
    in `size` (220 and 221: each node's own count, no part of the header), which the script then learned to leave out
    of the comparison; testnet's one node gave a header and the script refused to write on one source. **Not run:**
    `refresh-anchors.sh` writing anything, or its comparison after that change (the first node stopped taking
    connections), and so not the tests over a new checkpoint: the vectors in `vectors/` sit just above the present
    one, and a checkpoint above them may want them refreshed (`docs/maintaining.md`); a reorganisation over the split
    code (`undone`), for that reason;
    a payment on mainnet or testnet with it; the app on a phone with `Answers.kt` (it compiles and its tests pass; no screen was looked at); the fuzz
    targets for longer than that, in CI, or in the phone build; a fuzz target for the JSON of REST answers (those are
    read in the middle of the requests that fetch them); the app's reading of a sync, a receipt, an offer list and
    the wallet file, which is still in `MainActivity.kt` and untested.

## 62. Six tests leaned on which header the release checkpoint was

The first refresh by `./refresh-anchors.sh` (mainnet, 1,914,880 to 1,922,384; both nodes agreed, so the comparison
finding 61 left unrun has now run and written) made six tests fail. None was a fault of the wallet; each had taken
something from the checkpoint header that a new header does not have.

- **A nonce mined for that header** (`tests.rs` `a_header_with_a_table_index_of_0_is_judged_not_a_panic`, and
  `tachys-verify/tests/pow.rs`, which would have failed next, with the hit the reference node computed for it; and
  `witness.rs` W5, whose three nonces are for headers made from it). The old header is now kept as
  `vectors/header-1914880.json` and these tests read that, so the nonces, and the reference node's hit, stay good.
- **A box id that moves with the checkpoint's height** (`wallet.rs`
  `a_payment_after_one_given_up_spends_one_of_its_coins`, `witness.rs` W2). Both say "box selection alone takes the
  big box"; the selector takes the greatest id first, and the small box (created a hundred blocks below the
  checkpoint) had the smaller id only by chance. The big box is now one whose id is the greater.
- **The checkpoint being an epoch's last block** (`forged_chain.rs`, two tests): 1,914,880 is 14960 * 128 and
  1,922,384 is not, and the forged chains halve their difficulty at the block after the checkpoint, which the rule
  allows only at an epoch's first. The tests' made-up checkpoint is now put on such a height. The wallet itself
  does not ask this of a checkpoint (testnet's, 642,400, is not one either).

**Tests:** none new; the six changed as above. **Run:** `cargo test --workspace --no-fail-fast` over the new
mainnet checkpoint: 993 passed, 0 failed; clippy clean; `tachys version`: checkpoint at height 1922384, 1 day old.
`tachys tips` on mainnet from an empty state directory: agreed with 8 peers on a tip at 1,923,113, linked to the new
checkpoint by 719 headers.

Testnet has one well-known node, and the script as finding 61 left it would write its header only on that node's
word. It now also asks each network's explorer (`api.ergoplatform.com`, `api-testnet.ergoplatform.com`) for the id
at the height and counts one that gives the same id as a source: the id is the hash of the header, which a new test
holds both checkpoint files to (`the_id_each_release_checkpoint_gives_is_the_hash_of_its_header`). An explorer that
does not answer is not counted; one with another id stops the refresh. `./refresh-anchors.sh testnet` (one network
only, also new) then wrote testnet's checkpoint at 659,184 (from 642,400), the node and the explorer agreeing.
Whether the node and the explorer are run apart from each other is not known to us: [UNVERIFIED].
**Run:** `cargo test --workspace --no-fail-fast` over both new checkpoints: the tachys crates all pass (the new test
among them); in the vendored codec one or two of its timing tests (`concurrent_readers_over_budget_*`,
`read_frame_body_steady_slow_sender_survives_many_deadlines`) failed on each of three runs, on a machine whose load
average was 9 to 11 from other work (they have failed so before, and passed on a quiet machine; they read no
checkpoint). Clippy clean. `tachys tips --network testnet` from an empty state directory: agreed with 2 peers on a
tip at 661,154, linked to the new checkpoint by 1960 headers.
**Not run:** a second mainnet refresh (`--check` showed three sources agreeing at 1,922,393; nothing was written),
which is what would show that no mainnet test leans on the header any more.

## 63. The first release by the workflow (v0.0.2): what it caught, and what a person caught

v0.0.2 is the first release made as `docs/maintaining.md` now says: CI on the commit, the tag, the workflow's draft,
the APKs added by hand. Three things went otherwise than the steps said.

- **CI's audit failed on the commit before the release's** (RUSTSEC-2026-0592, `url` 2.5.8, a stack overflow in
  `Url::origin()` on nested `blob:` URLs; it comes in through the signing library's `ergo-chain-types`). `url` is
  now 2.5.9 in `Cargo.lock`. Whether the wallet ever reached that function was not looked into. The release
  workflow does not run the audit: it was step 1's wait for CI that stopped a tag here.
- **The APKs first built for the release were signed with the debug key.** No key was named to Gradle on the
  build machine, and `assembleRelease` then falls back to the debug key (`android/app/build.gradle.kts`), succeeds,
  and says nothing. They were renamed for upload before `apksigner verify --print-certs` showed `CN=Android Debug`
  and not the fingerprint in `SECURITY.md`; they were not uploaded. Built again with the key named through the
  environment, both give `6501129c…9d20ff7b`. `docs/maintaining.md` step 3 now says to check the fingerprint
  before adding them, and how to name the key for one build. The build now refuses too: a release build (APK or bundle) with no key named fails
  with a line saying what to name, unless `-PtachysIdSuffix` is given, which makes the copy that installs beside
  the real app and is still signed with the debug key. A key that is named but is not the project's is not
  refused: the build cannot know the project's, and someone building from source has their own.
- **`gh attestation verify` did not exist in the maintainer's `gh`** (2.45.0, Ubuntu's package; the command came in
  2.49). With 2.105.0 it passed on the program downloaded from the draft: built and signed by
  `.github/workflows/release.yml@refs/tags/v0.0.2` of this repository. Step 4 now names the version.

The fuzz targets, which `docs/maintaining.md` asks for before a release, were run after the tag and before the
draft was published: no crash.

**Tests:** none new. **Run:** on the commit tagged (14b364c): `cargo test --workspace --locked`, all passed; clippy
clean; CI's three jobs passed, `oldest-rust` and `app` for the first time; the release workflow passed and opened
the draft. All four files downloaded again from the draft: `sha256sum -c SHA256SUMS` OK for each. The four fuzz
targets for 600 s each, the four at once, each from the corpus earlier runs had left and its seed
(`runs/2026-11-23-fuzz-v0.0.2.txt`): box proofs 32.6 million runs, peer messages 20.2 million, signed bytes 3.8
million, headers 2.1 million; nothing written to `fuzz/artifacts/`.
The build's refusal, on the build machine: `assembleRelease` and `bundleRelease` with no key, refused; with
`-PtachysIdSuffix=.test`, built, `CN=Android Debug`; with a key made for the test, built, that key's certificate;
`testDebugUnitTest assembleDebug` (what CI runs), passed.
The released 32-bit APK on a phone (a Galaxy Note 2, SGH-T889, LineageOS on Android 7.1.2, over adb): the phone
held a debug build of 0.0.1 signed with the debug key and refused the release over it
(`INSTALL_FAILED_UPDATE_INCOMPATIBLE`, as Android does for any other key); with that build uninstalled, and its
testnet wallet with it, the release installed, the phone says `0.0.2-spike`, version code 2, not debuggable, and
the app started and was still in front some seconds later with no crash of its own in the log.
**Not run:** `assembleRelease` with the project's key since the refusal was added; the 64-bit APK on a phone; the
32-bit one for more than starting (no screen was looked at, no wallet made or restored); either installed over
v0.0.1's release (which is what shows the key is the same one to a phone: what this phone held was a debug build); the Linux program from the release run for anything but its checksum and attestation (the one
`./build-linux.sh` makes is not expected to be the same bytes); the fuzz targets with inputs over 4096 bytes, in
the phone build, or for the JSON of REST answers; `cargo audit` in the release workflow.

## 64. The app runs the core in its own process; calls run side by side

The app started the core as a program for each thing it did. Findings 47 and 48 left it so on purpose: the phone
build aborted on a panic, and calls into the library took turns. Both had to change before the core could move into
the app's process, and a third thing turned up on the way. What a C caller or an Apple app would need came with it.

- **Calls took turns, and the app's screen would have waited its turn.** `tachys::call` held one lock for the whole
  call, because the answer under way, the network and the peer protocol's magic were one each for the process. The
  app asks the core for things on the thread that draws the screen (the rows of a QR code, a wallet's name, a new
  wallet) while a sync runs on another; as separate programs those ran side by side, and under the lock the screen
  would have stopped for as long as the sync took. Each call now owns those things (`own.rs`; in `tachys-net`,
  `Own`): the thread that makes a call and every thread of the runtime it starts are told which call they work for.
  The lock is gone. A thread no call has taken shares one set, which is what the tests that run a command's parts
  rely on.
- **A connection to a node outlived the call that opened it.** The HTTP client was one for the process, with the
  connections it keeps open. Run as a program that is one per command. In a process that goes on living, a call
  would have sent its request down a connection left open by a call minutes before; if that connection was dead by
  then, a GET is sent again on a new one and a POST is not (ureq 2, `unit.rs`: only idempotent requests are retried),
  and a payment is a POST. Found by reading, before any build ran on a phone; not seen to happen. Each call now has
  its own client and leaves no connection for the next.
- **The phone build aborted on a panic.** The `phone` profile no longer says `panic = "abort"`: a panic in a
  command is caught where it always was in the other builds and answered with code 70.
- **The C interface** (`crates/tachys-c`, `tachys.h`): `tachys_call(args, n_args, input, n_input)` and
  `tachys_free`, as a shared and a static library. The command runs on a thread of its own with 8 MiB of stack,
  what the program's main thread has, because a thread an app calls from may have far less. The input lines are
  wiped when the call ends and an answer when it is freed.
- **The JNI entry** is one method, `Native.call(args, input)`, and only arrays of bytes cross it (UTF-8 strings each
  ended by a 0 byte; back come the code, the length of the output, the output and the sentences). It calls four
  functions of the JNI by their place in its table, which the JDK's `jni.h` and the NDK's both give as 171, 176, 200
  and 208, so the crate needs no JNI library.
- **The app** calls `Native.run` where it started the program (`MainActivity.kt`, `Native.kt`); what it makes of an
  answer is unchanged. `build-core.sh` builds `libtachys_c.so`, refuses one without the JNI entry, and removes the
  old program from `jniLibs`. An app built without the library says so in every answer.

What this costs, plainly. A stack overflow or an abort inside the core now closes the app; it used to end only the
core's own process, and the app showed a failure. The box proofs that overflowed the stack are bounded before they
are walked (finding 52) and the decoders were fuzzed (finding 57), which is evidence and not proof. The seed phrase
and the keys made from it are wiped where this project's code holds them; what the signing library leaves in freed
memory used to go with the core's process and now stays in the app's until it is overwritten. The core is larger:
6.0 MB for arm64 and 3.8 MB for 32-bit ARM, from 4.0 and 2.9 as a program (the program for arm64 built with
unwinding is 4.7 MB, so about a third of the growth is the unwinding and the rest is being a library; why a library
is that much larger was not looked into). The release APKs grow from 3.8 and 3.4 MB to 4.5 and 3.7 MB.

**Tests:** `library.rs`: `calls_from_several_threads_run_at_once_each_on_its_own_network` (six threads, both
networks, twenty calls each, every answer its own) and `a_call_does_not_wait_for_one_that_is_still_running` (a QR
code asked for while `tips` waits on a silent peer) in place of the test that calls took turns. `tests.rs`:
`a_call_keeps_no_connection_to_a_node_open_for_the_next_call`. `tachys-c/tests/c.rs`: four, calling the interface
as C would (a password and a Japanese phrase as input lines; NULL, a missing list and bytes that are not UTF-8
answered as misuse without repeating them; calls at once from threads with 64 KB of stack). `NativeTest.kt`: how
lists and answers cross, always; and, when the build machine has the library and says where, the core called through
the JNI entry in the tests' own JVM (a wallet made, sealed, opened, restored; six threads on two networks). CI now
builds that library and fails if any app test was skipped.
**Run** on the build machine (`runs/2026-11-23-in-process-core.txt`): the tests of the four tachys crates, 160
passed, none failed; clippy clean over the four; a C program compiled against `tachys.h` with `-Wall -Wextra
-pedantic -std=c99` and run against the shared and the static library; the app's 13 tests with the core loaded,
none skipped; `assembleDebug`; both phone libraries built, each with the JNI entry among its three exported names
and no build-machine path, the arm64 one aligned for 16 KB pages; the phone profile built for this machine; the
release build of the copy that installs beside the app, whose APKs carry `libtachys_c.so` and no `libtachys.so`,
and whose shrunk code still names `Native` and `call`.
**Run on a phone** (the same log, its last part; added the same evening, once the Galaxy Note 2 was reachable):
the release build of the copy that installs beside the app (shrunk, 32-bit, signed with the debug key), on Android
7.1.2, on mainnet with a read-only wallet. Android loaded the library and the first sync ended "synced"; the balance
shown (20.…… ERG, one box, six tokens, proven at 1923407) is what the command line answered for the same address
from the build machine a minute later (207…… nanoERG, one box, six tokens, tip 1923408). Three times a sync
was started and Receive opened straight after: each time the QR code was drawn, and on going back the header still
read "syncing…". A wallet was renamed while a sync ran. Details opened. The app's process was the same one from
first start to last.
**Not run:** anything that needs a key, on a phone: New wallet got as far as the phone's screen-lock prompt, which
was not answered, so no seed was sealed or opened, and nothing was restored, signed or sent. Testnet: its difficulty
had fallen to 1 (two nodes' last headers, over REST), under the floor of 6 the testnet wallets here remember, and
`tachys tips` from the build machine, with the build from before this change, took no header from either peer that
answered; so no payment could be tried there by any build. The arm64 library on a phone; the Pixel 6; the camera;
an emulator. The vendored codec's tests and `cargo audit`, which CI runs. The workflows as changed. The oldest
Rust (1.89). The fuzz targets since. Anything for an Apple target. The rig.

## 65. The app can seal a wallet with a password of its own

**What was wrong.** On a phone every seed phrase was sealed with one password the app makes, keeps in the keystore
and gives up only to the phone's screen lock. So a wallet could be handed to no one without handing over the
screen lock, which opens the whole phone and every wallet in the app; and an agent, which cannot answer a screen
lock at all, could not be given one. (It showed when the in-process build was tried on the Note 2: New wallet
stopped at the screen-lock prompt, finding 64.) The command line has always sealed each wallet with the password
it was given.

**What changed** (the app only; the core is as it was). New and Restore ask what guards the wallet: the screen
lock, as before and by default, or a password, typed twice, of at least eight characters. Such a wallet is marked by
a file `own-password` beside its wallet file, which the core does not read. Whatever needs its key (Send, Sign,
consolidating, adding an address, showing the public key or the seed phrase) asks for that password in a dialog and
never for the screen lock; removing it asks for the password too. A password that does not open the phrase is
recognised by the core's `bad_password` field, and for such a wallet is answered "That is not this wallet's
password" and not with the lost-key sentence. Restoring a phrase whose wallet is on the phone, with a password
that does not open it, seals it again with the password given: that is the way back from a forgotten password,
and the way to change what guards a wallet. Two things found on the phone while trying it: after "Done" on the
keyboard the next tap on a button put the focus on the form's first field and brought the keyboard back over the
form (the screen now takes the focus a field gives up, and "Done" hides the keyboard); and why New or Restore did not
happen was said under the card, off the screen (it is now said beside the button).

**What it does not give.** The password is the whole wallet: whoever has it and the phone can read the seed
phrase out. It is sealed as the command line seals (PBKDF2-HMAC-SHA256, 128000 rounds, then AES-256-GCM), so a
copy of the wallet file can be guessed at off the phone, which the keystore's password (random) does not allow;
eight characters is a floor, not a judgement that eight is enough. The password is a Kotlin string while the app
holds it and is not wiped. The app lock is still the screen lock. Every wallet guarded by the screen lock still
shares one password.

**Tests:** `AnswersTest`: `aPasswordForAWalletIsLongEnoughTypedTheSameTwiceAndCountedAsTheCoreReadsIt`. That a
password crosses into the core as a line, and a wrong one comes back as a field, was already held by `NativeTest`
(finding 64). Nothing tests the screens.
**Run** (`runs/2026-11-23-wallet-password.txt`): the app's 14 tests, none skipped; the release build of the copy
that installs beside the app, on the Galaxy Note 2 (Android 7.1.2), on mainnet, driven over adb, the phone's
screen lock never given: a wallet made with a password, its twelve words shown; the words asked for again with a
wrong password (refused, in the sentence above) and with the right one (the same twelve); removal refused on a
wrong password and done on the right one; the wallet restored from its words with the password, to the same
address; an address added with the password; a mismatched pair of passwords refused beside the button; the
keyboard staying down after "Done" and a tap on a button.
**Run, a payment each way** (the same log, its last part): with a funded wallet of the maintainer's added to
that copy under a password, 0.01 ERG sent from it to the wallet made above and, once proven there (one block
later), the 0.0089 ERG left after the fee sent back; each signed on the phone, in the app's process, after the
password dialog over Send, and each taken by a node. A wrong password over Send was refused in the sentence above
with the form left as filled. Afterwards the app showed the funded wallet 0.0022 ERG lighter (two fees) with two
boxes, and the other empty; the command line on the build machine answered the same nanoERG, boxes and tokens for
the funded address.
**Not run:** a signing request or a consolidation from such a wallet, and the dialog over those; a payment in a
token, or with the fee in a token. A wallet turned from one guard to the other by restoring. A wallet guarded by
the screen lock, since the change. Testnet (finding 64). The arm64 build, the Pixel 6.


## 66. The app's screens are shared code, and run on a computer

**What was wrong.** The app was one Android program: its screens and wallet logic sat in one file with the
activity, the keystore, the camera and Android's own preferences, link and base64 classes. Nothing of it could run
anywhere else, and nothing tested a screen.

**What changed.** `android/shared` is a Compose Multiplatform module with two targets, Android and the JVM. The
screens and the wallet logic moved there unchanged in behaviour (`App.kt`, `Answers.kt`, `Native.kt`, `Codes.kt`),
and reach the machine only through `Platform` (files, settings, shipped files, clipboard, back button, screen
capture, scanner, and whether there is a screen lock or a camera). `android/app` is what is left of Android: the
activity, the keystore vault, the camera, and its `Platform`. `Main.kt` is the same screens in a window on a
computer, loading the core through the same JNI entry; with no screen lock there, every wallet has a password of
its own, and there is no camera or app lock. Receipts were coded with Android's `Uri` and `Base64`; they are now
coded by `Codes.kt`, held by tests to the same bytes. A payment's time in the history is formatted by Java's
classes in place of Android's. The app's tests moved to `shared/src/desktopTest` (`./gradlew :shared:desktopTest`),
and CI runs them there. What an iPhone would still need is in `docs/platforms.md`: the shared code is written
against the JVM, so it is shared between Android and a computer, not yet with iOS.

**Tests:** `CodesTest` (six: a purpose coded as Android coded it and read back; a link's query; base64 for links
against Java's own for every length to 70; a receipt with and without its payment; a payment request).
`ScreensTest`: `onAComputerAWalletIsMadeWithAPasswordOfItsOwnAndOpenedOnlyByIt` drives the real screens with the
core loaded and no window: a mismatched password refused beside the button and nothing made, a wallet made, its
twelve words shown, the file sealed and marked, the words refused to a wrong password and shown to the right one.
It lists one peer, a closed port of the same machine, so it reaches no network.
**Run** (`runs/2026-11-23-shared-screens.txt`): the 21 tests of the shared module, none skipped, with a display and
without one; `assembleDebug` and the release build of the copy that installs beside the app (its 32-bit APK
3739496 bytes, 3737888 before; `libtachys_c.so`, the three shipped files and the names `Native` and `call` in it);
the desktop app started in a window under WSL (its drawing fell back from OpenGL with a warning), where it made
its directory for the owner alone, loaded the core and agreed a mainnet tip; that release build installed over
the copy on the Galaxy Note 2 (finding 65's, with its two wallets), and there, on mainnet: both wallets shown as
before, with their balances; Receive with its QR code and Copy; the back button from Receive, Pending and Details;
Scan asking for the camera and showing the scanner; 0.01 ERG sent with a memo from one wallet to the other after
the password dialog, the receipt's box id checked from the payee's Receive ("Accepted: proven unspent at block
1923547 ..."), and the 0.0089 ERG left sent back; afterwards the paying wallet read 20.…… ERG, two fees less
than before.
**Not run:** on the phone since the move: a code read by the camera, a receipt read from its QR code (so the
purpose a receipt carries was coded there but not read back), a signing request, the app lock, anything behind the
screen lock. A window looked at by a person. Windows and macOS, at all. A payment from a
computer. The arm64 build. The workflow as changed.

## 67. The shared code uses nothing of the JVM; the app names the machine it is on

**What was wrong.** After finding 66 the screens and the wallet logic were shared between Android and a computer,
but written against the JVM (`java.io.File`, `org.json`, `java.math.BigDecimal`, `String.format`, Java's clock,
threads and locks), which an iPhone does not have: nothing stood ready for one. On a computer the sentences said
"this phone", and there was no way to run the app without the source tree. On a phone, turning the screen made the
activity again and dropped whatever form was open (seen on the Note 2, finding 66); and in a wallet's settings the
reason something was refused was written at the foot of the page, which could be off the screen (finding 65).

**What changed.**
- The shared code is in `commonMain` and uses only what every platform has. Amounts are shown and read by
  `Decimal.kt`, on the digits; JSON by `Json.kt`, two small classes with org.json's names over
  `kotlinx.serialization`; files by `Files.kt` over okio. What differs by platform is four declarations
  (`Machine.kt`: the call into the core, a background thread, a lock, the file system) and `Platform`. The build
  declares the iPhone targets so that the common code is compiled against what an iPhone has
  (`compileCommonMainKotlinMetadata`), and CI runs that. `iosMain/Ios.kt` is a first draft of the four for iOS and
  has never been compiled.
- One change in what is read: a field whose value is JSON's `null` now reads as absent. Android's own org.json read
  it as the text "null"; the org.json the tests have always run against reads it as absent, as this does.
- The sentences name the machine through `Platform.device`: "this phone", "this computer".
- `./gradlew :shared:createDistributable` makes an app for a computer with its own Java and the core inside
  (`Native.kt` loads the library from the app's resources when it is there).
- On Android the activity is no longer made again when the screen turns (`configChanges` in the manifest).
- In a wallet's settings a refusal is scrolled into view when it appears.

**Tests:** `DecimalTest` (five: what is shown, a balance cut to six places, what is typed, the two as inverses, an
amount more than nothing; the first three against `BigDecimal` on 20000 random amounts each and the edges).
`JsonTest` (three: every field of every answer in `vectors/app/` read by every method the app uses, against
org.json; what is written read back, a Long exact; what is missing or not JSON). `ScreensTest` now also holds that
no sentence on the screens it passes says "phone" on a computer. `CodesTest` as before, on the common code.
**Run** (`runs/2026-11-24-common-code.txt`): `compileCommonMainKotlinMetadata`, which first named three uses of a
platform (`Math.abs`, okio's `FileSystem.SYSTEM`, a nullable setting) and passed once they were gone; the 29 tests
of the shared module, none skipped; `assembleDebug` and the release build of the copy beside the app (32-bit APK
3782604 bytes, 3739496 before); the packaged app for Linux built and run for 70 s under WSL: it loaded the core
from its own resources and agreed a mainnet tip.
**Run on the phone** (the same log, its last part; the Galaxy Note 2, mainnet, the copy beside the app with the
two wallets of finding 65): both wallets and the token amounts on the cards read as before the change (to the digit; the figures
are left out of this file, as they name the maintainer's wallet); a Send form half filled, the screen turned and turned back: the address and amount still
there; a wrong password over Send refused; 0.01 ERG typed and sent, then the 0.0089 ERG left sent back, each
signed after the password dialog. In between, both wallets showed the coins as "seen in a block only one node has
shown yet" for some syncs, with the amounts exact (0.01 and 20.…… ERG), until the peers reached the block:
the state the roadmap's item 6 describes, not this change. Afterwards the paying wallet read 20.…… ERG, two
fees less. In a wallet's settings, Add an address (at the top of the page) with a wrong password: the page moved
and the refusal was on the screen.
**Not run:** on the phone: a token sent, the fee paid in a token, a signing request, the history's times, the
camera, anything behind the screen lock. Anything for an iPhone, including whether `iosMain` compiles. The
packaged app on Windows or macOS, and any installer. A window looked at by a person. A payment from a computer.

## 68. An offer that could not be checked was reported as no offer; a fee in a token left nothing to pay itself with

**What was wrong.** Found by the maintainer trying to pay a fee in SigRSV from the phone, where the app said "No
offer for SigRSV could be proven right now" although one was on the chain. Two faults, one behind the other.
- `wallet babel-list` proves each offer a node lists against the agreed chain. When the node was a block ahead of
  the peers (roadmap, item 6), or did not answer, the lookup could not be checked, and the command answered that as
  success with an empty list: `ok: true, offers: []`, the reason only in a sentence. The app refreshes the tip and
  asks again when the command fails; it never failed, so it never asked again. Reproduced from the build machine
  with the same address: `the proof matches no header of the agreed chain among its newest 4 (1923610..1923613)`
  with the node at 1923614, exit 0.
- With the price found, the payment was refused: `no proven offer covers 2100000 nanoERG for the tokens this wallet
  has (1 offers seen, 0 token units available)`. The whole 135 SigRSV were being sent (Max), so none was left for
  the fee, which is paid in the same token. Nothing in the app kept the fee back, and the refusal did not say that
  this was the matter.

**What changed.**
- Core: a lookup that could not be made or checked is a failure (exit 1) with `proven: false`; `offers: []` with
  `proven: true` means it was checked and there are none. `wallet send --babel` gives the same reason in place of
  "no proven offer". Its refusal for too few tokens now says what the fee would cost, what is left after what is
  being sent, and how many fewer to send.
- App: the retry now happens; if the offers still cannot be checked it says so, and no longer that nobody is
  offering. With the fee in a token and its price known, what the fee may cost is kept back from that token: the
  row reads "Available: 104 (31 kept for the fee)", Max fills that in, more than that is marked as too much, and an
  amount typed before the fee was switched (or before its price arrived) comes down to it. A check before signing
  says "send at most N" if it is still over.

**Tests:** `a_babel_offer_is_proven_under_the_agreed_tip_or_not_used` now also holds that a lookup above the agreed
tip ends with 1, `ok` false and `proven` false, and one under it with 0 and `proven` true.
`whenTheFeeIsPaidInATokenWhatItMayCostIsKeptBackFromWhatCanBeSent` (the arithmetic of what is kept). Nothing tests
the Send screen's part.
**Run** (`runs/2026-11-24-token-fee.txt`): the tachys crate's tests (96 passed) and clippy over the four; the 30
tests of the shared module; on the Galaxy Note 2, on mainnet, by the maintainer's hand: with the first fix, the
price shown ("1 SigRSV buys 0.0001 ERG, so this costs at most 31 SigRSV") and then the refusal above; with the
second, "Sent 104 SigRSV. Fee paid in tokens: 21 SigRSV." Read from a node afterwards: the transaction spends the
wallet's box (0.001 ERG, 135 SigRSV) and the offer's box (1.001 ERG); it pays 104 SigRSV with 0.001 ERG to the
payee, returns the offer's box 0.0021 ERG lighter and 21 SigRSV heavier, leaves the wallet 10 SigRSV with 0.001
ERG, and pays the miners 0.0011 ERG.
**The maintainer's word, not seen from here:** that the paying wallet was one behind the phone's screen lock (it
had been restored that way for this), and that the payee's address was read by the camera. If so, this one
payment is the first on this build of a token sent, a fee paid in a token, a key opened by the screen lock and a
code scanned.
**Not run:** the amount coming down on the screen was not watched (the screen was read only after the payment).
The retry when a node is a block ahead, on a phone. A signing request. `babel-offer`. Any of this on a computer.

## 69. An outside model read findings 64 to 68; what held, and what changed

**What was done.** The branch was given to an outside model with a long context (SubQ's `subq-savant-1.4`, through
its API with retention off; no agent, no tools, nothing but the files), blind: told what the change set out to do
and asked to find what is wrong, not told what we thought weak. One call over the whole change (the tree, the diff
and findings 64 to 68, about 250000 tokens in) spent all of its 128000 tokens of output reasoning and answered
nothing. Four calls over smaller slices, each with one question, answered: the C boundary and calls side by side;
the code that replaced the JVM's classes, against the Android code before; the screens; the draft for an iPhone.
They made 34 claims. Each was checked against the code here before anything was changed.

**What held, and was changed.**
- A payment link with a % that starts no byte read `amount=1%2` as 12 ERG, filled into Send: the Android code
  before dropped such a parameter (Java's decoder refused it), and the replacement kept the stray % and the digits
  ran together. A payment link's values are now decoded strictly, and one that cannot be read is dropped; bytes
  that are not UTF-8 likewise. (Receipts are read leniently, as before.)
- On a computer a wallet whose `own-password` mark was missing fell back to the screen-lock path, where the
  desktop's guard says yes to everything: it could be removed with nothing asked. Where there is no screen lock
  every wallet is now one with a password of its own, marked or not. A mark that cannot be written is no longer
  ignored: the wallet just made is not kept. A wallet sealed again by restoring over it is checked to open with
  the new password before its mark is changed.
- The price of a fee paid in a token was asked for once, for the first token on the list, and kept when that token
  was taken off with another still there: the screen then quoted and kept back the wrong token's price. It is now
  asked for whenever the fee's token changes.
- A token said to have fewer than no decimal places stopped the Send screen (`units` failed on it; `BigDecimal` had
  not). Read as before now.
- Removing a wallet, or making a folder, failed loudly where `java.io.File` had only said no (okio throws): a
  wallet folder that could not be deleted would have stopped the app. They say no again.
- What a call held of an answer or of its input was freed unwiped (the answer may be a seed phrase): a call's
  report, sentences, captured output and unread input are now wiped when it is dropped. The input lines given to
  `tachys_c::call` are wiped on every way out, not only when the command returns; the JNI entry wipes the strings
  it had made when a later one is not UTF-8; the Kotlin side no longer leaves a copy of the input in a stream's
  buffer.
- A payment's result and receipt stayed on the Send screen when another wallet was chosen to pay from.
- `tachys.h` said nothing is written to stderr; a panic's one line is. It says so.
- `platforms.md`: the commands were for a POSIX shell only though Windows was named; the draft's path was wrong; it
  did not say that the iPhone framework must be declared and the core linked into it, without which the link
  fails; its list of what a `Platform` must give left out six members; it assumed an Apple-silicon Mac.
- `JsonTest` did not compare the `get…` readings, which the app uses on wallet files. It does now.

**What did not hold.**
- That a thread tokio keeps for blocking work might not belong to the call, so that two calls could see each
  other's network or a seed phrase could be written to the process's output: it does belong
  (`a_thread_the_runtime_keeps_for_blocking_work_belongs_to_the_call_too`), and no command makes a thread outside
  its runtime.
- That the common-code check works with or without the iPhone targets, so that the docs' claim for it is wrong:
  tried both ways with a JVM call planted in the common code. With the targets, `Unresolved reference 'java'`;
  without them the task is skipped and the call compiles.
- That every sync after the first fails because the chain files are copied without overwriting (okio's copy
  overwrites; the reviewer did not have `Files.kt`). That the app lock is asked for through a wallet's password
  (Settings is given the phone's guard). That the iPhone draft is outside any compiled source set (the slice
  flattened its path).
- That a receipt's purpose reads `+` as a space where Android did not: the reviewer reasoned from `Uri.decode`;
  the app used `Uri.getQueryParameter`. Not settled here: Android's source was not at hand. Left as it is; the app
  itself always writes a plus sign as %2B.

**Known and left.** A seed phrase shown, and a password typed, are Kotlin strings, which cannot be wiped (finding
65). JSON's null reads as absent (finding 67). `units` differs from `BigDecimal` on text no field can produce (a
sign, a space, an exponent). The runtime's worker threads have tokio's default stack, as they had when the core was
a program. On iOS one lock serves every `locked` block, which is its one use today.

**Tests:** `aPaymentLinkThatCannotBeReadGivesNoAmountAndNoNote` (and the strict decoder against Java's on eleven
values); `aTokenSaidToHaveFewerThanNoPlacesIsReadAsBigDecimalReadItAndStopsNothing`; `JsonTest` with the `get…`
readings; `ScreensTest`: a wallet on a computer with its mark deleted is still one with a password of its own;
`a_thread_the_runtime_keeps_for_blocking_work_belongs_to_the_call_too`.
**Run** (`runs/2026-11-24-outside-review.txt`): clippy over the four crates; their tests, 161 passed; the shared
module's, 32, none skipped; the common-code check; both phone libraries and the app built.
**Not run:** this build on a phone. The fee's price asked again when its token changes, the result cleared on a
change of wallet, the mark that cannot be written, and the reseal check have no test and were not tried by hand.
The wiping was read, not observed. The reviewer's corrections to the iPhone draft's build were written into the
docs as steps and not into the build, since nothing here can try them. No second reviewer, and no person.

## 70. Three more reviews by models; one writer of a wallet at a time, and what else held

Claude read the whole repository in the session that wrote this, running the tests and clippy before reading; the
maintainer then gave it two more reviews of the same tree by other models. Every claim was checked against the code
before anything changed. None of the three is a person's review.

**What held, and was changed.**
- **Two commands could write one wallet at once.** A command read `wallet.json`, worked, and wrote it back whole, with
  nothing held between; only the payments log was locked. Run together, in each of 40 rounds one of two quick commands
  failed with "could not write" (both wrote the same `wallet.json.tmp`, and the second found it already moved). By
  reading, not run: a sync holds what it read for seconds while it talks to nodes, and a payment that was noted as
  waiting in that time was written over by the sync's older copy, with no error; in the app, the sealing of old
  plain-text phrases ran beside the first sync, and whichever wrote last undid the other (a phrase back in plain
  text, or the boxes just proven gone until the next sync). Each command that writes a wallet now takes a lock on
  `DIR/wallet.lock` before it reads the file and keeps it until it ends (`util::turn`); a command inside another is
  the same call and shares it; the ones that only read (`address`, `mnemonic`, `pubkey`, `derive`, `babel-list`) take
  none. `wallet new` on one directory twice at once could each have found no wallet and the second have written over
  the first's phrase: it is under the same lock. A file written whole now has a name of its own beside it and the
  directory is synced after the move. In the app the sealing waits for the work under way and holds the screens' one
  turn; a new name, a new address and a payment kept as a promise are asked for off the thread that draws, since
  each may now wait behind a sync.
- **A policy file with a rule misspelt.** `allowed_payee` for `allowed_payees` was a policy with no list of payees:
  anyone could be paid. (A limit misspelt was already zero.) A policy that names anything but its five rules is now
  refused whole.
- **`tachys pay --token … --erg …` paid the token and dropped the ERG** without a word: the box got the least a box
  may hold. Both are now paid, and the policy is asked about both.
- **An incoming payment held as a promise and then made void read as "Received"** in the app: the core takes a void
  box off the boxes expected, and "not expected" was all the screen looked at. The app now reads the wallet file's
  `void` list and says so.
- **An amount in a payment link was what was left after dropping everything but digits and points**: `1,5` read as
  15, `0.01e2` as 0.012, and filled the Send screen (the same slip finding 69 fixed for a stray %). It is taken only
  if it is written as an amount.
- **`shownFixed` threw on a token said to have fewer than no decimal places** (`shown` and `units` were made safe in
  finding 69; this one was missed). Only called with nine places today.
- **`erg` in the `balance` answer, and two sentences, went through a float** (the roadmap had it). Written from the
  whole number now.
- **The balance the screens show is the app's own reading of the wallet file**, and nothing tested it. It is moved out
  of the screens' file (`View.kt`), adds as the core adds (held at the top, never wrapped), and is tested on
  `vectors/app/wallet-file.json`, which a test of the core holds to what the core writes and to the core's own sums.
- **`--net-file` leaked a network for every call**, in a process that goes on living: one is now kept for each file.
- **A node that answers at both `http://HOST` and `https://HOST`** was asked at the plain one, which always answers
  sooner. It is now asked at the second only. (Most nodes offer no https, and those are chosen as before.)
- **The sums a signing request is shown by could wrap** in a release build (the request's writer chooses the
  amounts); they are held at the top, as the policy's are. A state directory is made for its owner only, not made
  and then closed.
- **`Core` read the machine's name from a variable the screens set**, so it said "phone" on a computer if asked before
  a screen was drawn. It reads the platform's own. The app's About card said 0.0.1; it asks the core.
- **CI**: the workspace's tests run to the end whatever fails (four of the vendored codec's tests go by the clock and
  come first; when they failed, none of the wallet's own ran); every action is named by its commit, in both
  workflows, and `cargo-audit` by its version; a job builds the phone libraries with `android/build-core.sh`.

**What did not hold.**
- That the iPhone draft's `s.cstr.ptr` is dead before `tachys_call`: inside `memScoped`, `ptr` allocates in that
  scope and lives to its end (by Kotlin/Native's documentation; nothing here can compile it). One reviewer quoted an
  `Ios.kt` that is not the file in the repository.
- That `docs/maintaining.md` says "the three crates": it does not.
- That nodes should be ranked https first, or plain HTTP refused: nearly every node is plain HTTP only (roadmap,
  open item 5). Only the node that offers both was changed.
- The code quoted for `pay` was not the code, though what it described was true.

**Known and left.** Each call starts a runtime with a thread for each core (a reviewer's point about an old phone:
not measured, so not changed; the commands block inside it, and one thread could starve them). The iPhone draft
does not wipe the C copies of the input lines, and one lock serves every `locked` block. In the app, restoring a
phrase over a read-only wallet still runs on the thread that draws, and now waits there if that wallet is syncing.
Two `tips` at once on one chain directory are not kept apart (roadmap). A token amount is a `Long` in the app: a
sum above what that holds shows as the most it holds, which no token on the chain can reach.

**Tests:** `two_commands_that_write_one_wallet_take_turns_and_both_changes_are_kept`;
`a_command_that_only_reads_the_wallet_does_not_wait_for_one_that_writes`;
`two_writers_of_one_file_each_move_in_a_whole_file`; `a_policy_that_names_a_rule_this_build_does_not_know_allows_nothing`;
`erg_asked_for_beside_a_token_is_paid_with_it_not_dropped`; `erg_is_written_from_the_whole_number_and_agrees_with_it_at_any_size`;
`a_node_that_answers_both_ways_is_asked_over_https_only`; `the_wallet_file_the_app_is_tested_on_is_one_this_build_writes`;
in the app, `ViewTest` (five), `anAmountInAPaymentLinkIsTakenOnlyIfItIsWrittenAsOne`,
`aBalanceOfATokenSaidToHaveNoPlacesOrFewerStopsNothing`.
**Run** (`runs/2026-11-24-two-reviews.txt`): the two commands at once, before (40 of 40 failed) and after (none
failed, none lost); clippy over the four crates; the workspace's tests, 1009 passed; the shared module's, 39, none
skipped; both phone libraries and the debug app built.
**Not run:** this build on a phone. Either workflow since it was changed: the `phone-core` job, the actions named by
commit and the toolchain given as an input are as written, not as run. The silent loss between a sync and a payment
was read, not reproduced, before or after; `pay` with a token and ERG was tested as the command it builds, not as a
payment. The app's waiting for its turn (the sealing, a name, an address, a promise) has no test and was not tried
by hand. The private network kept once was not run on the rig. No person has reviewed any of it.

## 71. The code is formatted and split by what it does; more of the app is tested

No change to what anything does. After finding 70 the maintainer asked for the long lines to go, for the two
longest files to be split, and for whatever tests made sense.

- **Formatted.** The four tachys crates and the fuzz targets are rustfmt-formatted and CI checks it; `vendor/` is
  not touched (the packages are named: a bare `cargo fmt` would rewrite it). `.git-blame-ignore-revs` names the
  commit. About 190 lines stay long: a statement that is one long sentence is not broken by rustfmt.
- **`wallet.rs` is `wallet/`**: `mod.rs` (what every subcommand works from, the door in, and the small commands),
  `request.rs` (a signing request), `send.rs` (a payment built, held to the policy, handed on), `settle.rs` (boxes
  proven and payments settled), `tests.rs`. `build.rs`, which gathers the options the commands read, now reads the
  directories under `src` as well; the list it gathers is the same, compared before and after.
- **`App.kt` is eight files**: `Core.kt` (the app's wallet logic, which now imports nothing that draws), `Widgets.kt`,
  a file for each group of screens, and `App.kt` with what is left: the screens' frame and the one turn at a time.
- **`cargo tests`** (`.cargo/config.toml`) is `cargo test --workspace` without the four tests of the vendored codec
  that go by the clock, and CI runs the same, then those four alone with their failure shown and not counted.

**Tests** added. In the core: `a_wallet_asked_for_twice_at_once_is_made_once_and_keeps_its_phrase`;
`a_turn_is_waited_for_no_longer_than_the_call_has_and_is_shared_within_a_call`;
`a_policy_with_a_rule_misspelt_signs_nothing` (through `wallet send`, with nothing signed or counted);
`a_private_network_is_made_once_for_its_file_and_not_once_a_call`. In the app: `CoreTest`, five tests of `Core`
with the library loaded and no screen: a wallet made, sealed, named, given an address and read back; a wallet
already here not added again, in a sentence that names the machine; a read-only wallet made whole by its phrase;
plain-text phrases sealed with the wallet otherwise as it was; the version. `ViewTest`: where a sent payment stands,
for each result the core gives.
**Run:** `cargo tests`: 1009 passed, none failed, the four left out; clippy and the format check over the four
crates; the shared module's tests, 45, none skipped; the common-code check; the debug app built.
**Not run:** this build on a phone, nor the app in a window after its split: one test draws a screen, so that the
screens still work is the compiler's word and that test's. The workflows have not run since they were changed.

## 72. The peer protocol's codec is the wallet's own

The wallet spoke the peer protocol through a vendored copy of a full node's peer stack: about 39,000 lines in three
crates, of which it used a connection's read and send, the handshake, six kinds of message and the reader and
writer of whole numbers. That is now `crates/tachys-net/src/wire.rs`, 873 lines, and the vendored crates are built
for the tests only.

- **What it is.** VLQ and ZigZag numbers as the reference node writes them (a signed number widened as the JVM
  widens it; a length of at most 31 bits); a message's frame with its four-byte Blake2b checksum; the handshake
  with its features (mode, session, REST address, local address, and any other kept as it came); inventory,
  modifiers, sync info in both forms, and the NiPoPoW request and answer. A connection is a socket and a buffer:
  it keeps no clock, because every read in the client is already made under a time limit, and it holds at most one
  frame of at most the vendored codec's limit. No room is made on a count a peer gives beyond what the bytes in
  hand could hold.
- **What it is not.** It does not use `sigma-ser` for the numbers, as was first thought: that reader wants a seekable
  stream and bounds a length at 32 bits where the reference node's is 31, and the whole of it here is seventy lines
  over a slice. It has no tracing, no database of peers, no pool of readers. sigma-rust's own `ergo-p2p` crate was
  looked at and is a stub (its encoder and its handshake are `todo!()`).
- **What it is held to.** The vendored codec, by tests (`tests/wire.rs`): the same bytes out for the same thing, the
  same thing read from the same bytes, and the same bytes refused, on values and bytes made at random and on valid
  messages damaged a byte at a time; and messages across a socket between the two connections, both ways. Five
  faults were planted in the new codec to see that the tests notice: four were caught at once, and one (fifty
  headers of sync info refused) was not, because the test never wrote a message of fifty; it does now, and catches
  it. The `peer_message` fuzz target runs the two decoders side by side and fails if they disagree.
- **One place it differs, on purpose:** a frame whose length is over the limit is refused by the frame reader itself;
  in the vendored codec the connection refused it and the frame reader alone would have waited for the bytes.
- **Smaller:** the program is 0.52 MB smaller stripped (11.48 to 10.97 MB), the phone's library 0.13 MB (64-bit) and
  0.03 MB (32-bit); eight crates left the program, `redb` and `tracing` among them. `tachys-net` alone went from
  forty crates to fourteen.

A screen test failed once on the way, for a reason of its own: it holds that no sentence on a computer says "phone",
and the new wallet's seed phrase had that word in it (about one wallet in 170). It leaves the numbered words out now.

**Tests:** `tests/wire.rs`, eight (named for what each holds); the `peer_message` fuzz target.
**Run** (`runs/2026-11-25-own-codec.txt`): the eight; the five planted faults; the fuzz target for five minutes,
4.9 million inputs, no failure; on mainnet, `tips` with the build before and the build after: the same tip, eight
peers in eight groups, 1703 headers linked back to the checkpoint by each; `sync` with each: proofs fetched from
fourteen and fifteen peers and refused for the reason finding 2 gives; `cargo tests`, 1017 passed; clippy and the
format check; both phone libraries; the app's 45 tests and its debug build.
**Run afterwards** (the same log): the rig, one recipe at a time with nothing else running. light-wallet,
light-overlay, offline-payee and store-forward PASS, so the messages only the rig uses (a box proof over the peer
protocol, a carried payment, a wallet serving another) have crossed between real nodes and wallets through this
codec. dishonest-payer INCONCLUSIVE twice, as on 2026-11-23: part 1 ran through, and in part 2 the rig's nodes did
not reorganise. On a Galaxy Note 2 the core, built for the phone and run as a program from adb's shell with a state
directory of its own, agreed on the mainnet tip from eight peers and linked 1741 headers to the checkpoint in 47
seconds; the build machine and a public node gave the same tip.
Then, the phone unlocked, the app itself on that Note 2 with the new core: a sync of two wallets, Details and
Receive, a balance the build machine proved the same, and 0.01 ERG paid from one wallet to the other on mainnet,
its receipt proven from the build machine a block later.
The payment back had to come from a wallet guarded by the phone's screen lock, which was not given: the app asked
for it, was refused, said so and signed nothing. The maintainer then made it by hand, and the build machine proved
the result (the coins gone from that wallet, 0.001 ERG left, in a block three later).
**Not run:** a signing request, and testnet, on the phone. The
vendored codec is the measure here, not the reference node: where the two differ, this one differs with it. The
fuzzing was minutes, not days.

## 73. A second reading by an outside model: findings 70 to 72; what held, and what changed

**What was done.** The tree as pushed to `main` was given to the outside model of finding 69 (`subq-savant-1.4`,
through its API with retention off; no tools, nothing but the files), blind, in four calls of one question each:
the wallet's own codec beside the vendored one; the turn at a wallet and the whole-file writes; the policy, `pay`
and the node list; the app's shared code. About 300000 tokens in, all four answered. They made 37 claims. Each was
checked against the code, and where it could be, by a test, before anything was changed. No person has read any of
this.

**What held, and was changed.**
- In the app no wallet could be made, watched or restored once a first sync had left a chain to copy: the copy
  went into the new wallet's folder before the folder was made, and failed (`FileNotFoundException`, seen in a
  test written for it). The folder is made first. It was not met on the phones; whether their wallets were all made before a sync, or
  before the shared code, was not looked into.
- Work asked for one wallet read which wallet was chosen again after its sync of the chain, seconds later: with
  another chosen meanwhile, a payment asked for from one was signed by the other, where one secret opens both (two
  wallets behind the screen lock). Send, a signing request, a receipt, consolidation, a new address, a name and a
  promise now keep to the wallet they were asked for, and the wallet that pays or signs cannot be stepped past
  while work is under way.
- The screens' one turn (`busy`) stayed taken if the work failed, and nothing could be started again. It is given
  back whatever becomes of the work.
- One offline payment going out marked every waiting one as sent in the app's history. They are marked when none
  is left waiting.
- A payment settled with a result the app has no words for read "Not included: its coins are back", and one with
  no height read as confirmed 107 times. The core writes neither today; the first now says it is not known, the
  second says "Confirmed".
- A token a node says has 2147483648 decimal places stopped the screens that show it. What a node reports is held
  between 0 and 30.
- A policy that names a rule twice was read by its last value (`"allowed_payees": ["9friend"], "allowed_payees":
  []` let anyone be paid), and `"allowed_payees": null` read as no list. Both are refused whole, as an unknown
  rule is.
- `pay` went on if the policy file vanished between its two looks at it. `wait --receipt` with 63 letters beside
  a `--tx` waited on the receipt and never looked at the transaction; 64 letters that are not hex passed as an
  id. Both are misuse now.
- A node list remembered by an earlier build could name a host at both `http` and `https` and was used as it
  stood while recent. It is put through the same rule as a new one.
- A wallet file that is a link was read through the link and written over it: `wallet encrypt` reported the
  phrase sealed and left it in plain text at the other end. A whole-file write now goes where the link leads.
- `outbox` wrote the held payments with no turn at the wallet, beside a sync that writes them under one. It takes
  the turn for as long as it runs, and tells the wallet a promise is void before it removes the file, not after.
- An offline payment's parcel was written before the wallet noted the payment: with the wallet not saved, a
  signed payment was out and its coins still counted. The wallet is written first and put back if the parcel
  cannot be.
- A peer answering a request for headers could have every header it sent kept, asked for or not, for as long as
  the wait lasted (`fetch_run_forward`). Only what was asked for is kept. A connection kept the room its largest
  frame had taken (up to 8 MB) for as long as it lasted, where the vendored one gave it back; it does again.
- The fuzz target said it compared the two decoders and, for a frame, compared nothing; for a handshake it
  compared four fields, and for sync info the headers run together. It compares the frame (but for the one
  documented difference), the whole handshake as each writes it out again, and the headers one by one. The
  differential test's rounds never reached a decoder with one more than the most (neither writer will write
  that): written by hand now, 401 ids and 51 headers are refused by both.

**What did not hold.**
- That `put_i32` writes ten bytes where the node writes five (the reviewer was unsure, and had not the vendored
  number code): the vendored writer writes the same ten, held by a test; the node's own code was not read here.
- That a turn can deadlock on two spellings of one directory, or miss its deadline on another thread: a call
  names a directory one way, and a command runs on the thread that set the deadline (by reading).
- That the app's own network option is overridden when old phrases are sealed: the core reads the first of two.
  That a signed request can come back `queued`: it needs the network to be read at all. That a payment whose
  outcome is unknown is not under Pending: the core lists it as waiting.
- That scanning an address on Send should clear an amount already typed, and that a phrase being restored should
  be hidden as it is typed: both are as meant (the maintainer has not been asked).
- That the daily limit trusts the clock and the log: so `agents.md` says; the agent must not be the wallet's user.

**Known and left** (`roadmap.md`): `outbox --peer` removing a payment a node has only asked for; `pay` not
itself refusing a second payment after `outcome_unknown`; a held payment that cannot be read leaving its boxes
expected; the mark for a wallet's own password; `last-tx.json` holding the last signed transaction after a node
refused it (as it does after signing with no `--broadcast`); the directory synced after a write only on Unix,
and a failure of that not reported; the modifiers limit above the frame limit, as in the vendored codec.

**Tests.** `a_policy_that_names_a_rule_twice_or_gives_one_as_null_allows_nothing`,
`a_remembered_list_that_names_a_host_both_ways_is_used_the_sealed_way_only`,
`a_file_that_is_a_link_is_written_where_it_leads_and_stays_a_link`,
`the_room_a_large_frame_took_is_given_back_once_it_is_read`; the outbox added to
`a_command_that_only_reads_the_wallet_does_not_wait_for_one_that_writes`; two cases of misuse in `cli.rs`; the
counts over the most in `a_count_a_peer_gives_makes_room_for_no_more_than_the_bytes_it_sent`. In the app:
`aWalletIsMadeAfterAChainHasBeenAgreedOnAndIsGivenIt`, `workAskedForOneWalletStaysWithItWhenAnotherIsChosenMeanwhile`,
two cases in `aPaymentSentIsSaidToStandWhereTheWalletFileSaysItStands`. The first four Rust tests and the outbox
case were each seen to fail with the fix taken out, and the app's first with the folder not made.
**Run** (`runs/2026-11-25-subq-codec-turns-policy-app.txt`): `cargo tests` and clippy clean; the app's 47 tests;
the fuzz target for 90 s, 1.5 million inputs, the two decoders never apart. The `phone-core` job of finding 70
has since run on GitHub and passed. The rig, on a release build of this change, one recipe at a time:
`store-forward`, `offline-payee`, `light-wallet` and `light-overlay` PASS (the first two write a parcel and run
the outbox, with the wallet written before the parcel and the outbox under the wallet's turn);
`dishonest-payer` INCONCLUSIVE as before, on the rig's own fault ("the reorganisation did not happen: A kept its
branch").
**Not run:** this build on a phone.
No test for: the headers kept by `fetch_run_forward`, the parcel's order, `pay` with the policy gone, the app's
`busy` given back, the offline payments' marks, a token's decimals held. The model's answers are kept outside
the repository.

## 74. Storage rent in a signing request, and the app lock after a screen-lock question is turned down

The wallet was searched for six kinds of fault that wallets are known to have: a link or code that reaches a
shell or the system's opener, an app lock that can be got round (a seed phrase shown where the lock or the
screen guard does not reach), a box handed back that miners may soon take as storage rent, requests fetched
from an address a page chose (or over plain HTTP after HTTPS), a page's text drawn as HTML, and a token's
amount shown with other decimal places on the signing screen than elsewhere. Two were found here; four are not.

**What was wrong.**
- *Storage rent.* A miner may take rent from a box once it is 1 051 200 blocks older than the creation height
  written in it, and takes it whole, tokens too, if it holds less ERG than the rent. In a signing request that
  height is the author's to write. `wallet request` never read it: a request that handed the wallet's coins back
  in a box written as made at height 0 was shown as an even exchange and signed (seen: the new tests below fail
  with the old `request.rs`, the signing going on as far as the node).
- *App lock.* `onStop` does not lock while the app's own screen-lock question is up (it cannot tell that question
  from leaving). Leaving the app at that moment left it unlocked: whoever opened it next from the recent apps and
  turned the question down saw the wallets. (Paying and the seed phrase still asked for the lock each time.) By
  reading the code; not seen on a phone.

**What changed.**
- `wallet request` measures each output to the wallet against the agreed tip. One that would be open to rent
  within about a year (262 800 blocks) is listed in `rent_soon` (`output`, `created_at`, `rent_in_blocks`) and
  said in a line, and `--sign` refuses. With no agreed tip it is not measured (`rent_checked: false`) and
  `--sign` refuses too. The app's Sign screen says the request is not signable before the button is pressed.
- A screen-lock question that is not answered locks the app again when the app lock is on.

**What is not here, and why** (by reading and by search of the tree):
- Links: nothing runs a program or opens a link (no `Runtime.exec`, `ProcessBuilder`, `Desktop.browse` or URI
  handler). The one intent filter takes `ergopay:` and only shows the request. A scanned `ergo:` code fills the
  Send screen, its address cut to letters and digits and its amount taken only as digits. The core is called
  in-process with each value as one argument.
- Seed phrases: shown only on the screen, under `FLAG_SECURE`, after the screen lock is asked for each time
  (`open(…, always = true)`), and dropped when the app locks. The one dialog asks for a wallet's own password.
  On a computer nothing guards the screen, and a wallet there always has a password of its own.
- Fetching: a request that names a server (`ergopay://`) is refused, and no ErgoAuth exists. Every HTTP agent
  is built with `redirects(0)`; an address a peer advertises is taken only as `http(s)://host[:port]` and only
  if it resolves to public addresses; a node at both `http://` and `https://` is kept at the second.
- HTML: nothing draws HTML or Markdown (no web view anywhere); a token's reported name is cut to 24 characters
  without control characters and drawn as plain text.
- Decimals: the wallet view, Send and the Sign screen all take a token's from one place, the list shipped with
  the app first, then the node's report, marked `*` and said to be unproven; an unknown token is shown in whole
  units by its id.

**Known and left:** a receipt (`wait --receipt`) whose box is already open to rent is accepted all the same,
and nothing warns of the wallet's own boxes nearing the four years (consolidating renews them). A peer's
address is resolved to check it is public and resolved again when it is asked, so a name that answers
differently the second time is not caught; what a node answers is proven against the chain all the same.

**Tests.** `a_request_that_gives_coins_back_in_a_box_written_as_made_years_ago_is_shown_but_not_signed` and
`a_request_is_not_signed_when_there_is_no_agreed_tip_to_measure_storage_rent_from`, each seen to fail with the
old `request.rs`; `a_request_that_gives_coins_back_in_a_box_made_now_passes_the_storage_rent_check`.
**Run:** `cargo tests` and clippy clean; `:shared:compileCommonMainKotlinMetadata`, `:shared:desktopTest` and
`:app:compileDebugKotlin` pass.
**Not run:** this build on a phone; the app lock change is untested beyond compiling.

## 75. Storage rent on the wallet's own boxes and on receipts; a payment renews what is near it

Left open by finding 74: a receipt whose box was already open to storage rent was accepted, nothing said when the
wallet's own boxes neared the four years, and consolidating, the one way to renew them, wanted two boxes. A wallet
with one old box could renew it only by paying itself.

**What changed.**
- *The rule, in one place* (`wallet/mod.rs`): a box is open to rent `RENT_PERIOD` (1 051 200) blocks after the
  creation height written in it (`rent_in`); "near" is within `RENT_MARGIN` (262 800, about a year). The signing
  request of finding 74 uses the same.
- *The wallet's boxes.* Each sync writes into every box of the wallet file the height it is open to rent from
  (`rent_at`; an older build keeps the field and reads past it), and `status` lists the boxes near it
  (`rent_soon`). The agent's `balance` lists them too. On the app, the Details screen says how many, and the Boxes
  screen says of each near box in about how many days it is open to rent.
- *A payment renews them.* The maintainer's suggestion: chain users renew their boxes by using them, and the one
  left exposed is the user who pays once a year. So a plain payment or a burn also spends the wallet's boxes near
  rent (up to twenty, the oldest first, and no more than sixty kinds of token in all), and gives their value and
  tokens straight back as one box of change made at the tip. What leaves the wallet, and what a spending policy
  counts, is the same; the answer lists them as `renewed`. A payment whose fee is paid in a token is left as its
  offer was worked out. Nothing renews boxes on its own, between payments.
- *Consolidating* takes the oldest boxes first when there are more than sixty, and renews a single box when it is
  near rent (the app's button then says "Renew this box").
- *Receipts.* `wallet receive` gives each proven box its `created_at` and `rent_in_blocks`, and says so of one near
  rent. The agent's `accept`/`wait` refuse a box open to rent now or within a week (`RENT_REFUSE`, 5040 blocks;
  `code: failed`): a miner may take it, whole if it holds little ERG, before the payee can move it. Further off,
  it is accepted, and the payee's next payment renews it. `receipt.rent_in_blocks` says which.

**Tests.** `a_payment_also_spends_the_boxes_near_storage_rent_and_gives_them_straight_back` and
`one_box_near_storage_rent_is_renewed_by_consolidating_and_a_fresh_one_is_not`, each seen to fail with the old
`send.rs`; `a_payment_spends_no_extra_box_when_none_is_near_storage_rent`;
`the_boxes_near_storage_rent_are_listed_nearest_first_and_each_is_marked_with_when_it_is_open_to_it`;
`a_receipt_whose_box_is_open_to_storage_rent_within_a_week_is_not_accepted` (the refusal, on its own). In the app:
`aBoxNearStorageRentIsCountedAndOneAYearAwayOrNotYetMarkedIsNot`.
The four kept `wallet send` answers the app is tested on (`vectors/app/send-*.json`) carry the new `renewed`.
**Run:** `cargo tests` (1029 passed) and clippy clean; the app's 48 tests, `compileCommonMainKotlinMetadata` and
`:app:compileDebugKotlin` pass.
**Not run:** this build on a phone; a sync, a receipt or a renewing payment against a live node. The refusal of a
receipt near rent is tested on its own, not through `accept` against a node with a proven box.

## 76. The extended public key is the one EIP-3 names

`wallet pubkey` exported the account node `m/44'/429'/0'` (depth byte 3). EIP-3 ("Export and import of public keys")
names `m/44'/429'/0'/0`, depth byte 4, and the importers read whatever they are given as that node, so they took the
addresses as its direct children: ergo-appkit 6.0.1 (`Bip32Serialization.parseExtendedPublicKey`, then
`Address.createEip3Address`) and Nautilus (`HdKey.fromPublicKey`, its pinned `@fleet-sdk/wallet` 0.12.0) each showed
0 of 3 of the wallet's addresses from it, the same wrong ones. Run, not read; the runs are in the skunkyard repo,
`research/pq/xpub-interop/`. (Finding 44 set aside a review point that the child number should be hardened. For the
old node BIP32 would have written `0x80000000`, so the point was right in BIP32's terms; for the node exported now the
child number is 0, as BIP32 and appkit both write.)

- *Now* it exports `m/44'/429'/0'/0`, with the fingerprint of `m/44'/429'/0'`; the hex is byte-identical to appkit's
  `serializeExtendedPublicKeyBip32`, and appkit and Nautilus derive the wallet's addresses from it. The answer adds
  `path` and says in a line that whoever holds the key sees every address, including ones not used yet.
- *A record.* Each showing is appended to `pubkey-shown` beside the wallet (owner-only). The account node's chain code
  now stays on the device; a post-quantum move that proves ownership by revealing a chain code should use a node
  whose chain code never left it, and the record says which have. Showing the key still takes no turn at the wallet.
- A key exported before this change shows other addresses in any importer; export it again.

**Tests.** `the_public_key_is_the_one_eip3_names_and_its_showing_is_recorded` (pins appkit's bytes for the test
phrase, reads them back as an importer does, checks the record), seen to fail with the old `cmd_pubkey`.
**Run:** `cargo tests` (1030 passed) and clippy clean.
**Not run:** the app's Show public key screen (it shows the `base58` field, which carries the new node).


## 77. A first run on testnet stopped at height 670,209: the difficulty-step check held testnet to mainnet's rule

A first run links every header since the release checkpoint, and each must follow the one before at the chain's own
difficulty (`tip::continues`). That check allowed a change only at an epoch's first block and only between half and
one and a half times, EIP-37's limit. The node applies EIP-37 on mainnet alone (`HeadersProcessor.scala:340`:
`isMainNet && height >= 844,673`); testnet keeps the earlier rule, which has no limit on a rise. Testnet's difficulty
went from 1 to 2 at height 670,209 (an epoch's first block), and every first run on testnet stopped there.

- *Now* a rise at an epoch's first block is unlimited off mainnet (`continues_with`, `judge_with`, `step_limited`),
  and a fall is still held to half on every network: a cheaper chain is what a forger wants, and a rise only makes
  forging dearer. The first fix dropped both limits off mainnet; the forged-chain and witness tests went red on it
  (they forge cheaper chains on a private network), which is why the fall limit stays.
- Found while testing a wallet's migration to a post-quantum vault on testnet (skunkyard
  `research/pq/wallet-migration/`).

**Tests.** `off_mainnet_the_first_block_of_an_epoch_may_rise_by_any_factor_but_fall_only_by_half`; the forged-chain and
witness tests unchanged and green. **Run:** `cargo tests` (1031 passed) and clippy clean; a fresh first run on testnet
links ("verdict: Agreed") where it stopped at 670,209 before.

## 78. Two shapes of bytes the reference refuses and the signing library read: one of them ran it out of stack

Before 0.0.3 was tagged the fuzz targets were run, as `docs/maintaining.md` asks. Three ran clean. The other,
`signed_bytes`, stopped in its ten minutes on 3,401 bytes: one that picks the decoder, and 3,400 that read as the
start of a transaction and then as one type inside another, thousands deep. sigma-rust's type reader calls itself once
for each and had no limit on that, at the revision pinned (688511d) or on its `develop` branch today (2026-12-15). A
stack that runs out ends the process, and since finding 64 the process is the app.

- *What it took, at the old revision in a release build on x86_64.* A type inside a type costs about 845 bytes of
  stack: a run of the collection code about 2,500 long overflows 2 MB, and one about 9,900 long overflows 8 MB. The
  3,400 bytes found overflow 2 MB and on 8 MB end in an ordinary error of reading; a debug build overflows 8 MB on
  them too.
- *Where it could be reached.* Every byte string the wallet hands to those decoders: a signing request (`wallet
  request --code`), a payment carried for another wallet (`serve --accept-parcels`, the outbox), a payee's address,
  and the boxes and transactions a node or peer sends, as bytes or as JSON. A command's own thread has 8 MB
  (`crates/tachys-c`; the program's main thread by Linux's default), so there it took some 9 to 10 KB. But `serve
  --accept-parcels` reads a peer's payment on a worker thread of the runtime, which has 2 MB (finding 69 left it so):
  the 3,400 bytes found, parsed on such a worker as an installed program runs it, overflowed it, and they fit in a
  carried payment (16 KB). So a stranger could end a wallet that was carrying payments for others. That was run as the
  parse on a worker, not through `serve` end to end. 0.0.1 and 0.0.2 pin the same revision, so have it (not run on
  them); 0.0.3, merged and not yet tagged when this was written, is to be tagged with what follows in it. It ends
  the program; nothing here moves money.
- *It was known elsewhere.* The reference stops at the ninth type read inside another since sigmastate 6.0.7
  (`SigmaConstants.MaxTypeDepth` = 8; a code that stands for two collections counts once), which the node ships since
  v6.0.8. mwaddip/sigma-rust, the fork mwaddip/ergo-node-rust builds on, has the same bound since 2026-11-07.
  ergoplatform/sigma-rust does not have it on `develop`; it was offered there on 2027-01-01 as pull request 1072,
  open when this was written. Its value and sigma-proposition readers are bounded at the pinned revision (110
  levels); the type reader was not. A second reading of the library's source, by another run of the model that wrote
  this and told nothing of the finding, found this reader too: its word, no person's.
- *The second shape.* sigmastate 6.0.7 changed one more rule of reading (1020): a collection is refused when its
  elements are of a type the reference calls zero-width (`Unit`, a collection of such, or a tuple of nothing else).
  The library lacked that rule too: it read such a collection, and made room for every element it is said to hold. It
  is reached from the same inputs.
  A pull request to ergoplatform/sigma-rust has offered the rule since 2026-11-26 (1035, by a-shannon; open, and
  not reviewed by a maintainer there: the one review on it is this project's maintainer's, of 2026-11-28, which found
  the branch and the v6.0.8 jar agreeing on 834 inputs); mwaddip/sigma-rust has it. The rest of what 6.0.7 changed, read as a list of files and their differences
  and not line by line, is its build and its compiler. Releases of the reference before 6.0.7 were not gone through in
  this way, nor those after it (the node's v6.0.9 ships 6.0.10).
- *Now* sigma-rust is taken from the maintainer's fork, cafebedouin/sigma-rust, at 9a59066 (branch `tachys-pin`): the
  revision pinned before and three commits. Two are ours (the bound's title, constant and error name are mwaddip's, as the commit says): one that counts a type's depth as the reference does and
  refuses the ninth with `TypeDepthExceeded` before reading it, and an earlier one that makes seven of the library's
  existing tests reach their limit without a type that deep. The third is pull request 1035's commit as its author
  wrote it. The type commit adds seven tests. With the check removed six fail and the seventh ends the test program;
  with it moved after the read, or with any one of its twelve nested reads left uncounted, at least one does. The
  reference (sigmastate 6.0.7) was asked at each boundary the tests hold, for both rules, and answers as the library
  now does; the 3,400 bytes themselves were not put to it. What the reference refuses at those boundaries the wallet
  now refuses too: whether the chain holds a box with a type that deep or a collection of that kind was not looked
  for, and such a box the wallet could no longer read. None of the three commits has been reviewed by sigma-rust's
  maintainers.
- *Left.* A tree read on its own, without the size flag, is kept by the library as unparsed on any error, these
  included, where the reference refuses it (a payee's address is read so); that is the library's rule and was not
  changed. The runtime's workers still have 2 MB: the deepest expression the library allows (110 levels) parsed on 256
  KB in a release build, and needs more than 2 MB in a debug build. (Finding 80: that was one shape. Boxes held
  inside boxes take more, up to a megabyte in a release build, and the workers now have 8 MB.)

**Tests.** `a_transaction_whose_types_nest_thousands_deep_is_refused_on_a_small_stack` (the 3,400 bytes after the
first, kept as `vectors/transaction-types-nested-deep.bin`, on 256 KB) and
`a_collection_whose_elements_take_no_bytes_is_refused`: at the old revision the first ends the test program with a
stack overflow and the second fails, the collection being read. In sigma-rust, seven tests of the type rule; the
zero-width commit brings its own.
**Run:** on the manifests and lock files as committed: `cargo tests` (1033 passed), clippy, the format check and
`cargo audit` clean. sigma-rust's own workspace at 9a59066, all features: 1020 passed, clippy and format clean. The
four fuzz targets for 600 s each: 1.7 million runs of `signed_bytes`, 43.2 million of box proofs, 11.5 million of peer
messages, 2.6 million of headers, nothing written to `fuzz/artifacts/` (on the branch as first pushed, which differed
from 9a59066 in a changelog line and two lines of test helpers and in no line of the library). The rig, one recipe at
a time with nothing else running: light-wallet, light-overlay, offline-payee and store-forward pass; dishonest-payer
is inconclusive in its second part, the nodes not reorganising, as in the runs of findings 61 and 72
(`runs/2026-12-15-fuzz-and-rig-fork-pin.txt`). The parse on a runtime worker and the measurement of stack are in
this finding only, not in a log.
**Not run:** the app on a phone; the phone builds, 32-bit or 64-bit (ARM uses the stack differently, and was not
measured before or after); `serve` itself with a peer sending the bytes; the chain, for boxes either rule refuses.

## 79. The wallet wrote its session id as eight bytes where the reference node writes a number: a mistake copied with the codec it was held to

The wallet's own peer codec (finding 72, `crates/tachys-net/src/wire.rs`) is held by its tests to a copy of another
node's codec, byte for byte. That copy was of arkadianet/ergo as it stood on 2026-09-07. The node has since reached
v0.19.0 (2026-12-31), whose changelog lists the box proof the wallet asks for. With the copy moved to v0.19.0, four
of the eight tests that hold the wallet's codec to it failed. Each difference was
then read against the reference node's own source (its branch `v6.0.10` at 0053467, which is not a release: the 24
files read are byte for byte those of the release v6.0.9, and all but `ModifiersSpec.scala` those of v6.0.8; and
scorex-util's `VLQReader` and `VLQWriter`), which
is what decides: in five the wallet was wrong with the old copy and was changed; in one the wallet took the new
copy's rule, which is not the reference's (finding 80 took it back); and in one the new copy is stricter than the
reference and the wallet was left as it was. (As first written this said five and one, and counted the copy's rule
with neither: two of the four outside readings of finding 80 said so.)

- *The session id.* A handshake's session feature is the network's four bytes and a `Long`, which the reference
  writes with `putLong` and reads with `getLong`: ZigZag, then a number of one to ten bytes
  (`SessionIdPeerFeatureSerializer`). The wallet wrote eight bytes as they stand, and read eight. The reference
  reads a number from the front of whatever it is given and ignores the rest of a feature, and drops a feature it
  cannot read (`PeerSpec.scala`), so the handshake was taken all the same. By that rule the eight bytes of a time
  in nanoseconds, which is what the wallet sends, begin with 0x18 from before the first release until the end of
  January 2027, and 0x18 is a whole number in itself: 24, which is 12. So every wallet has told every reference
  node that its session is 12. That is worked from the source and not seen on a node. The reference uses the id to know a connection to itself. The wallet reads a
  peer's session id and does nothing with it. Nothing here moves money or changes what the wallet believes.
- *A number.* The reference reads at most ten bytes and drops what the tenth holds above the 64th bit
  (`getULong`); the wallet refused such a number. An unsigned short there is the number's low 32 bits, which must
  lie in 0 to 65,535 (`getUShort`); the wallet judged the whole number. A length or a count (`getUIntExact`) was
  already read as the reference reads it.
- *A declared address* whose length byte is under four is `getBytes` of a negative count in the reference, and the
  handshake fails; the wallet read it as an address of no bytes.
- *A header in sync info* must be under 1,000 bytes (`ErgoSyncInfoSerializer`, `headerBytesCount < MaxHeaderSize`);
  the wallet took and wrote one of exactly 1,000.
- *A feature whose bytes are not exactly what the feature is written as* (bytes after its end, a number written
  longer than need be, a mode cut short) is now kept as it came, as an unknown feature, where the wallet read
  what it could of it. This is the new copy's rule and not the reference's, which reads such a feature if it can
  and drops it if not; the reference writes no such bytes, so it changes nothing read from a reference node.
  (Undone in finding 80: the reference says a later node may add fields to a mode, and those are such bytes.)
- *Left as it was.* The new copy refuses a modifiers message of a kind it does not know. The reference takes any
  byte for the kind (`NetworkObjectTypeId.fromByte`), and so does the wallet still. The tests and the fuzz target
  now say that the copy refuses these and compare the two on the five kinds it knows.

Not gone through (finding 80 went through it): the rest of what the two codecs share with each other and not,
perhaps, with the reference. Two
such were seen in passing and not changed: both take a declared address only when its marker byte is 1, and both
refuse a modifiers message of none, which the reference reads as empty from v6.0.9 on (v6.0.8, which the rig runs,
refuses it as they do: `require(count > 0)`). The peer messages were otherwise
compared with the copy only, as before.

*The copy.* `vendor/arkadianet-codec/` is now the three crates at v0.19.0 (15f7c8d). It can no longer be the
sources alone and unchanged: two manifests name integration tests that are not copied, so those four lines are
taken out of each, and the unit tests read a page of upstream's documentation, one file of its `tests/` and 37 of
its test vectors (2.5 MB), which are copied (`NOTICE.md` there has the account). The copy wants a newer Rust than
the wallet (its `redb` wants 1.90, and upstream says 1.99.0 for the node; it builds and passes here on 1.98.1), so
CI's oldest-Rust job checks the program and the libraries on 1.89 and no longer their tests. (CI and the release
build have since moved from 1.98.1 to 1.101.0, and the workspace says 1.99.0 for the copy, as upstream does.) Its
serializer's tests are built at upstream's optimisation level, without which they overflow an 8 MB stack.

**Tests.** `a_session_id_and_a_number_are_written_and_read_as_the_reference_node_does` (since finding 80,
`what_the_reference_node_writes_and_reads_is_written_and_read_so`), whose bytes are worked by
hand from the reference's rules and taken from neither codec. With `wire.rs` as it was and the new copy, it and
four of the eight older tests in `crates/tachys-net/tests/wire.rs` fail; with the change all nine pass.
**Run:** in a scratch checkout of this branch: the suite as CI runs it (1275 passed, 1077 of them the copy's own),
clippy, the format check, `cargo audit` (as before: one allowed warning), `cargo +1.89 check` of the four crates
without their tests, and the `peer_message` fuzz target for 600 s against the new copy from the corpus already
gathered: 7.8 million runs, nothing written to `fuzz/artifacts/` (other work shared the machine)
(`runs/2026-12-31-codec-0.19.txt`). The lines of the reference quoted here were read at v6.0.10 on GitHub.
**Not run:** a handshake with a reference node or with a v0.19.0 node, on the rig or on a network, before or after;
the other three fuzz targets (none reads the peer codec); the rig; the app and the phone's library, which hold
`wire.rs`. That a v0.19.0 node's box proof is one the wallet takes is its changelog's word.

## 80. Four outside readings of findings 78 and 79; what held, and what changed

Before either finding was published, the tree was given to four readers that had none of this project's notes: SubQ's
`subq-savant-1.5` twice (once the wallet's codec beside the reference node's source for the same messages, 107,000
tokens of it, with the task finding 79 says was not done; once the whole of the wallet's Rust source with both changes,
367,000 tokens), and Gemini, Grok and a Claude each with the same tree and one open question: what do you make of
these changes, and what would you do to improve the repository. Every point that led to a change was checked against the
code before anything was changed, and where it could be run, run. What follows is what held. What did not hold, and what was
raised and left, are at the end.

**Money.** (0.0.1 and 0.0.2 have the first two, by their source; not run on them.)

- *Paying again after two payments given up.* A payment given up as "not included" can still confirm, so the next
  payment spends one of its coins (finding 50). The rule added one coin in all, and none if the selection already held
  a coin of any payment given up: with two given up, one of them stayed able to confirm beside a payment made in its
  place, and the payee could be paid twice (Claude). Run: with two given up, the new payment spent a coin of one only.
  Now it spends a coin of each that could still confirm.
- *A box id has one spelling.* A box is known by its 32 bytes, and an id was kept as whoever gave it had written it.
  The id of a box already held, given again in capitals, was proven (the bytes are the same) and kept as a second
  box: counted twice in the balance, and answered `first_seen: true`, which is what a payee is told to rely on to
  know a payment from one shown before (SubQ). Run: accepted as new. A node listing a wallet's boxes could do the
  same with each of them. Ids are now lower case wherever they come in (a receipt, `--ids`, a node's list), each
  once, and a wallet file that holds a box under two spellings keeps it once. A node's page of more than the 200
  asked for is cut to 200 and not taken for a full answer.
- *A carried payment that could not be checked* (a coin of it could not be read, or its spending proofs did not
  check here) was treated as one that can never be valid: a carrier deleted it, and a wallet it was held for was
  told its boxes were void. The signing library does not read and run all a node does, and finding 78 made it read
  less; a script may also hold later and not now. Such a payment is now set aside in `given-up/`, not sent, not
  deleted and not called void (Claude). The other path, by a node's REST interface, tries a refused payment twenty
  times before it sets it aside, and does not set aside one held for this wallet (finding 82 corrects what stood
  here: "did this already").
- *A policy file that could not be looked at* (a link that leads nowhere) was no policy, and the wallet signed as
  one without (Gemini). It is now a policy that cannot be read, and nothing is signed.

**What a peer could make the wallet hold or do.**

- *Headers.* A peer asked for headers may answer, for each id asked, with anything up to a whole message of 8 MB,
  and the loops that fetch headers kept what came for an id they had asked: up to 400 ids a round, so gigabytes
  (SubQ). The same kind of fault as finding 78, in the wallet's own code. Read, not run at that size. What is kept
  is now of a header's size, under 1000 bytes, the reference's own bound for a header in a sync message; block
  sections asked for by id are kept once each and to 16 MB in all. A message that could not be read, or one of no
  modifiers, also threw away the headers already fetched on that connection; they are kept.
- *The stack.* Gemini asked what bounds a box held inside a box: a box may hold a box as a
  constant, in its script or in a register, and that box another. Measured: the library does bound it (it refuses
  from 55 boxes deep through registers, and through a script's constants from 100 for size and from 109 for
  depth), but reading to that depth took
  between a half and one megabyte of stack through scripts in a release build on x86_64, and between two and four
  in a debug build. So finding 78's "parsed on 256 KB" was true of the shape it tried and not of the costliest,
  and a runtime worker's 2 MB, where a peer's payment is read, held it with a margin of two in a release build
  and not at all in a debug one. Workers now have 8 MB (`WORKER_STACK`), as a command's own thread has. Three of
  the four readers asked for that.
- *Interlinks* were packed by counting each id over the whole vector again (SubQ). They are counted in one pass now,
  to the same result.
- *`serve`* ended, as if its time were up, on the first connection it failed to take (Claude); it goes on. A
  carried payment was written in place and readable by all: a crash left half a file under the payment's name,
  which nothing read or replaced. It is written whole and for the owner alone.

**The codec, against the reference node's source** (finding 79's "not gone through"). SubQ went through every
message; the others found parts of the same. Changed, each on the line of the reference named in the code:

- *The session id* was the clock in nanoseconds: once finding 79 had it written properly, every peer was told this
  machine's time to the nanosecond. It is random now, as the reference's is.
- *A feature is read as the reference reads it*: from the front of its bytes, with what follows its last field
  passed over. Finding 79 had taken the copy's rule instead (only exact bytes are the feature), against which the
  reference's own source says a later node may add fields to a mode. A mode must be under 512 bytes and of a state
  the reference knows; its "verifies" byte is a signed one; any byte but nought says a NiPoPoW number follows. The
  made-up defaults for a mode cut short are gone: the reference drops such a feature, and it is kept as it came.
- *A declared address* follows any byte but nought, not only 1; it is four bytes or sixteen; its port, and a
  local address's, is at most 65535. Otherwise the handshake fails, as it does in the reference. The test finding
  79 added said, under a name that claimed the reference, that an address of no bytes is read: it is not (all
  four readers).
- *A modifiers message of none* is read, as none, and its size is counted as the reference counts it (the id and
  the bytes of each, not the four of its length). *Sync info* of no ids and one byte more is the older form.
- The largest frame taken stays 8,194,304 bytes; the comment that called that the reference's limit "with room to
  spare" was wrong (the reference takes twice that) and says so now.

The copy is now known to read otherwise than the reference in ten places (one of them, a modifiers message of none,
only since the reference's v6.0.9 of 2026-12-28), and each is an exception named in
`tests/wire.rs` and in the fuzz target, where the wallet is held to the reference instead. Two of the tests' own
weaknesses the readers named are mended: a message of a kind the copy does not know was passed over without the
wallet's reading of it being looked at (Grok), and the 64-bit signed numbers were not in the random rounds (Gemini).

**Smaller.** The three crates with no `unsafe` in them now forbid it, where the uncommitted edit of finding 79 had
taken them out of the workspace's lints (Gemini). A fee summed from a signing request's outputs saturates. The
README said no forged chain had been run against the wallet and that the in-process build had not been on a phone;
the roadmap and `docs/android.md` said otherwise, and were right. The roadmap's account of the codec, `SECURITY.md`
(which releases have finding 78) and two comments on what a panic does on a phone are brought up to date. Finding
78 said 0.0.3 "is tagged"; it was not yet. Finding 79 miscounted its own differences.

**Did not hold.** That a seed phrase in Japanese is restored wrongly by the app, which joins its words with a plain
space (Gemini): the signing library normalises a phrase (NFKD) before making the seed, and the wide space
normalises to the plain one. That the build script does not run again when a source file changes (Gemini): cargo
watches the whole directory named (cargo's documentation; not tried). That the box-in-box nesting has no bound
(Gemini): it has, as above. That a tenth number byte saying "more follows" might be read and not refused (SubQ's
second call, which did not have the source): the reference's loop ends in an error, and its first call confirmed
it. That the handshake has no mode by default (SubQ): the library's default has none, and the program's is the
light mode.

**Raised and left**, the readers' word unless it says otherwise:

- *For the maintainer to decide.* The vendored codec should leave the repository (all four, and the roadmap). The
  pin on a fork should be a tag, or the three commits kept beside it (Grok, Claude). The release job builds and
  attests with rights it holds while running tests (Claude). The fuzz targets are not built or run by CI (three).
- *Money and belief, not examined here beyond reading the place.* A box confirmed, undone by a reorganisation and
  included again keeps its first height, and one spent by this wallet and back after that spend is undone is
  called new (SubQ). A payment held for this wallet is called void when its inclusion could not be proven, which
  is also what a node that does not answer looks like (SubQ). The three chain files are written one after another
  and `tips` takes no lock (SubQ; the roadmap has it). The wallet file does not say which network it is of (SubQ).
  `sync` and `check` on testnet use mainnet's difficulty rule: `chain_params` sets no earlier rule (Gemini; read
  here, and so). A proof over the peer protocol may rest on any stored header, where one from a node's REST
  interface must rest on a recent one (Claude).
- *Secrets.* Copies of the seed phrase made by this project's own code are dropped without being wiped, against
  what `docs/json.md` says (SubQ, Gemini). 128,000 rounds for a password is the node's number and under what is
  now advised (Claude). On Android 12 and later a device-to-device transfer can carry the wallet file (Gemini).
- *A node or a peer.* A node's address is looked up once to see that it leads outside and again to connect
  (Gemini). `--relay-proofs` and the box of carried payments have no limit per peer, and `given-up/` none at all
  (SubQ, Claude). A first run's linking is bounded by time and not by headers (SubQ). A relay with `--follow-state`
  stops linking after a gap of twelve blocks (Claude).
- *The code.* Decisions that rest on a result's words, "not included" among them (Claude). `tips` is one function
  of 580 lines.

**Tests.** `a_payment_after_two_given_up_spends_a_coin_of_each`,
`a_receipt_in_capitals_is_the_same_box_and_not_a_new_payment`, `a_box_id_has_one_spelling_however_it_was_given`,
`a_policy_that_cannot_be_followed_is_a_policy_and_not_none`,
`an_answer_too_large_for_a_header_is_not_kept_and_a_bad_message_loses_nothing`,
`boxes_nested_in_boxes_are_refused_at_the_librarys_depth_on_a_workers_stack`,
`interlinks_are_packed_as_the_node_packs_them`, and
`what_the_reference_node_writes_and_reads_is_written_and_read_so` (finding 79's test, now of every rule above, in
bytes worked by hand). The first two were run against the code as it was and fail there; the sixth, read on 2 MB in a
debug build, ends the test program. `serve` after a failed connection and the page of more than 200 have no test of
their own; the carried payment that did not pass its check, and how a parcel is written, are in the rig's
store-forward recipe and in no test.
**Run:** the suite as CI runs it, on 1.98.1 (which CI pinned then) and on 1.101.0: 1282 passed on each, none failed (1077 of them the copy's own, 205 the wallet's, which were 198); clippy and the
format check on both; `cargo +1.89 check` of the four crates; the phone profile builds; `cargo audit` as before.
The `peer_message` fuzz target against the copy, with the exceptions: 10.6 million runs in 600 s, nothing written
to `fuzz/artifacts/`. The rig, one recipe at a time with nothing else running, on two v6.0.8 nodes: light-wallet
passes, and the nodes' logs show each of the wallet's handshakes read (18 and 7) and none refused; store-forward
passes, the payment with a broken proof refused, not sent, and set aside as a file for its owner alone
(`runs/2026-12-31-four-readings.txt`, with the stack measurements and the readers' models). The readers' answers
are kept outside this repository.
*Seen on the rig and left.* Node B penalised node A for passing on the wallet's own payment: its boxes are written
as made at the height the wallet's proof stood at, 32, and B had applied blocks to 29 ("creationHeight not exceeding
block height", "32 <= 30": a node checks against the block that would come next). The rig makes a block every two
seconds, and B was three behind. The same penalty is in the run
log of 2026-11-15, at a step where only node A's own wallet had paid, cut off before its reason.
**Not run:** the rig's other three recipes; the other three fuzz targets; the app, a phone, a stack on ARM; a node
other than the v6.0.8 jars (the codec was read against v6.0.10's source; v0.19.0 of the node the copy comes from
was not tried); a peer answering a header request with megabytes (the test sends a hundred kilobytes); the session
id as a node reads it, which no log here shows; and everything above that says read, not run.

## 81. A payment written at the newest header's height was refused by a node that had not applied that block yet

Before 0.0.3 the rest of what finding 80 lists as not run was run on its code: the other three fuzz targets, a
phone, and the rig's other three recipes. Two recipes passed. The third, dishonest-payer, failed, and not by the
rig's fault that had left it inconclusive before.

**What was wrong.** Every box of a transaction the wallet built, the change and the fee too, was written as made at
the height of the wallet's newest header (`send.rs`, `chain[0].height`). The reference node takes a transaction only
if none of its boxes claims a height above the block it would go into, and it means the blocks it has applied, not
the headers it holds ("Transaction outputs should have creationHeight not exceeding block height"). A node holds a
header before it has applied the block: for a moment after every block, and for longer when it is slow. Finding 80
saw this as a penalty between two nodes, and left it. In the recipe the second copy's payment was written at 64 when
node B had applied blocks to 61 (the rig makes a block every two seconds), and B answered it with 400, "64 <= 62 is
not true": a node checks a payment against the block that would come next. The payment that was to be the double
spend was never made.

**What changed.** A transaction's boxes are written as made `MADE_BEHIND`, four, blocks under the newest header
(`made_height`), and never under the newest of the coins it spends: the chain refuses that as well ("Creation height
of any output should be not less than" the inputs'), and a node that holds those coins is past their height. It is
set in one place, after the coins are chosen, for every command that builds a transaction: `send` (signed now,
signed to hand over, or written as a signing request), `consolidate`, `burn`, and a token fee and its offer. A node
up to five blocks behind its own headers now takes the payment: ten minutes on mainnet. Four is a choice, not a
measurement; B was three behind in each case logged here (64 against 61, 32 against 29, 22 against 19).

What it costs: storage rent runs from the height written, so a box the wallet makes reads four blocks older than it
is, eight minutes in four years. A script that asked for its box to be written at the height it is spent at would
refuse such a payment; the wallet pays into none of its own accord. The token-fee contract (EIP-31) is not known to
ask anything of a height, and a payment with a token fee was not made with the new heights, on the rig or anywhere.

**Seen beside it, and left.**

- *A payment of the reference node's own wallet is refused the same way.* In the light-wallet recipe node A's own
  wallet pays 0.5 ERG, and
  node B penalises node A for passing that payment on ("22 <= 20"). It was seen with the change above, and the
  run log of 2026-11-15 has it without. That is between two reference nodes and none of the wallet's doing. The
  other case finding 80 names, the wallet's own payment, is gone.
- *Why everything after the refusal failed too.* The recipe waited two minutes for the payment that was never made,
  and so came to height 128 with wallets still to start. The node's devnet settings put the difficulty from 1 to 32
  at height 128 (`version2ActivationHeight = 128`, `version2ActivationDifficultyHex = "20"`, in the jar's
  `devnet.conf`), which is not the first block of one of its epochs of sixteen. The wallet takes a change of
  difficulty only there, so a wallet that links across 128 refuses the chain (`UnsteadyDifficulty`): a first run
  could link 119 headers from the checkpoint at 8 and no more, at every try. A wallet that already holds a tip and
  next looks when the chain is well past 128 does not meet it, which is how the recipe had always passed that
  height, and did again with the change. On mainnet that height is 417,792, far under any checkpoint a release
  carries, and testnet's settings never reach theirs (2,147,483,647). The recipes are as they were.
- *The recipe's second part is inconclusive again*, with the change: the nodes did not reorganise after being
  joined, the rig's fault the roadmap names, as on 2026-12-15 and 2026-11-23. What the wallet does when a confirmed
  payment is undone has still not been seen on the rig.
- *On the phone*, an address field holding something that is no address is answered on the screen with
  "--address is not a mainnet address": a sentence that names a command-line option. And
  `./gradlew --offline assembleRelease` fails on the build machine where `assembleDebug` does not (a library the
  release variant needs was not in Gradle's offline cache); without `--offline` it builds.

**Tests.** `a_payment_is_written_as_made_a_few_blocks_under_the_newest_header_so_a_node_behind_takes_it`,
`a_payment_is_never_written_as_made_before_a_coin_it_spends` (a coin made at the newest header's height, and one
made the block before) and `the_height_a_payment_is_written_at_is_under_the_newest_header_and_not_under_a_coin_spent`.
Two tests of storage rent said a renewed box is written at the newest header's height, and now say four under it.
With `made_height` made to answer as the code did before, those five fail and the wallet's other 79 pass.
**Run** (`runs/2026-12-31-before-0.0.3.txt`): on 612b68c, before the change: `box_proof` 40.7 million runs,
`signed_bytes` 4.8 million, `header` 2.1 million, 600 s each, nothing written to `fuzz/artifacts/` (`peer_message`
is finding 80's). On a Galaxy Note 2 (Android 7.1.2, 32-bit), mainnet: the core as a program agreed a tip with six
peers, two of them Rust nodes (`ergo-rust 6.0.7`, `ergo-rust/0.18.3 6.0.9`) and four the reference, linked 12,803
headers from the checkpoint in 109 s, and proved six boxes of a recent block against that tip (four unspent, two
absent), the build machine giving the same tip and the same verdict; the app, as the copy that installs beside the
real one, started, synced, took a read-only wallet for an empty address and showed its balance as proven, with no
fatal line in the phone's log. The rig, one recipe at a time with nothing else running, on the two v6.0.8 jars:
light-overlay and offline-payee pass; dishonest-payer fails as above. With the change: the suite as CI runs it on
1.101.0, 1285 passed, none failed (208 of them the wallet's); clippy and the format check; `cargo +1.89 check` of
the four crates. The rig again, all five: light-wallet, store-forward, light-overlay and offline-payee pass;
dishonest-payer's first part runs through, node B taking the second copy's payment, and its second part is
inconclusive. In the nodes' logs of those five runs no payment of the wallet's is refused for its height.
**Not run:** the change on a phone, or on mainnet: no payment was made anywhere but the rig. A payment with a token
fee. A node more than five blocks behind, which refuses as before. The fuzz targets after the change (it touches no
reader of bytes). The 64-bit app on any phone; a wallet with boxes in the app's screens (the six boxes were proven
by the program); the screen-lock prompts. Rust 1.98.1, which CI no longer pins. A node other than the v6.0.8 jars.

## 82. Five readings before 0.0.3 of findings 78 to 81 and their code; what held, and what changed

Finding 80's own changes, the move to Rust 1.101.0 and finding 81 had been read by nobody but their author. Before
0.0.3 they were read five ways. Two were runs of the model that wrote them, each given the tree and none of this
project's notes: one read the code alone and wrote its verdicts before it saw what the findings say of it; one held
the findings, the run logs, the commit messages and the documents to their sources. Then the tree with what those two
had changed was given to Grok, to Gemini and to a Claude with no context, asked only to review it as before a
release. What follows is what held and what changed. The reports and answers are kept outside this repository.

**Money.**

- *A payment given up could still confirm beside one made in its place* (the Claude with no context). Finding 50's
  rule is that the next payment spends a coin of every payment given up, so that of each of them and it only one can
  confirm; finding 80 made it a coin of each. It looked for those coins among the ones the wallet can spend, and a
  payment given up that had none there was taken for dead. It is not dead while a payment that still waits holds its
  coin: the waiting one may never confirm. So: A to a payee is given up; B, to another, spends A's coin and waits; a
  payment made then to A's payee found no coin of A to spend and was built from others, and it and A could both
  confirm. Read, not run. Now nothing is signed while every coin of a payment given up is held by payments that still
  wait; the refusal names the payment and says to pay after a block. `docs/agents.md` said "paying again is therefore
  safe" and now says when it is refused.
- *A box named twice* (the reader of the code, run). `tachys boxes --ids` proved and counted a box once for each time
  it was named, in any spelling: `--ids ID,ID` answered two boxes and twice the value, and with `--address` a node
  that listed a box twice did the same. Finding 80 says ids are in one spelling "wherever they come in"; they were
  not there. Each is now taken once.
- *`wallet receive --pools --ids`* asked the pools before the ids were respelt, so a payment a node held was answered
  absent when its id was given in capitals (the same reader, run). The ids are respelt where they are read.
- *A page of a node's list with an entry that is no id* came out shorter by that entry, so it was taken for the last
  page and the list for everything. A page is now as long as the node made it, and a list with such an entry is not
  taken for everything.
- *A carried payment that could not be checked* was set aside whatever the proof it was checked against. On a proof
  from above the tip the peers agree on, which settles nothing, it is now kept and tried again (Gemini, and the two
  Claudes).

**The text**, held to its sources:

- *"v6.0.10" is a branch of the reference node, not a release* (its newest are v6.0.9, and v6.1.9 as a pre-release).
  The 24 files of it that findings 79 and 80 cite are byte for byte those of v6.0.9, so what is quoted stands; one
  rule is not v6.0.8's, which refuses a modifiers message of none. So of the ten places where the copy reads
  otherwise than the reference, that one is so only since v6.0.9, and the rig's v6.0.8 nodes refuse it as the copy
  does. Findings 79 and 80 and the roadmap now say which.
- *sigma-rust's pull request 1035* was called not reviewed. This project's maintainer reviewed it on 2026-11-28;
  no maintainer of that library has. Finding 78 and the roadmap now say that, and that the bound's title, constant
  and error name are mwaddip's.
- *`SECURITY.md` told a user of 0.0.1 or 0.0.2 of the crash and not of the two faults with money* that finding 80
  changed, which both releases have by their source. It does now.
- *The roadmap and the README* still said the fuzz had found nothing but box proofs. Finding 78 is a fuzz find.
- *The tests want Rust 1.99 or newer* since the copy moved, and only the manifests said so. The README, the
  contributors' notes and `AGENTS.md` now do. The program builds with 1.89 as before.
- *The node's answer was read two ways.* A node checks a payment against the block that would come next, so "32 <=
  30" is a node that has applied 29: findings 80 and 81 now both read it so, and the node behind was three blocks
  behind in each case logged, not "two and three".
- *Finding 80 said the REST path already set aside a carried payment it could not check.* It tries it twenty times
  first, and does not set aside one held for this wallet.
- *`docs/json.md` said in one place that `outbox` voids a payment whose signatures fail*, and in another that it does
  not (Gemini); it does not. `docs/android.md` said a release build with no key named is signed with the debug key;
  it is refused, but for the copy that installs beside the app (the Claude with no context).
- *Three comments said more than the code.* The comment on `check_parcel` stood on the type beside it, and said every
  refusal for good means the payment can be dropped. The limit on a modifiers message was called four times the
  reference's largest, and is the reference's own ceiling (four times its `maxMessageSize`). The fuzz target lets
  through a window of 64 bytes under that ceiling, which its comment called the last four.
- *Two measurements of finding 80 were made again and differ.* With the shape the committed test builds, boxes held
  in a script's constants are read to 86 deep and refused for size from 87, not from 100: the earlier figure was of
  another shape, which is not in the tree. And in a debug build a script of 110 nested expressions took more stack
  (4.9 MiB) than boxes inside boxes (3.5 through registers, 2.4 through a script), so boxes are the costliest shape
  found in a release build only. The 8 MiB the wallet gives a thread holds all of it. These are the first reader's
  runs on x86_64 and were not repeated.

**Changed by finding 80 and not said there** (the reader of the code): `tips` no longer turns to the next peer that
pushed the same tip when the first answers with a message that cannot be read, and treats that peer as one that did
not answer; fetching the headers that link a tip is tried four times after such a message; a policy file that
cannot be read also stops `wallet mnemonic` and makes `setup` answer that the wallet cannot pay. And one thing
finding 81 costs that it does not say (the Claude with no context, by inference): a payment whose boxes are all
written four blocks under the tip can be told from other wallets' in the chain.

**What did not hold.** Grok called the wallet's limit on a modifiers message 194,304 bytes above the reference's:
`2_048_576 * 4` is 8,194,304, which is the reference's number, and its own sum was wrong. What it said of the
comment beside it held, and is above.

**Raised and left**, the readers' word:

- A carried payment set aside because it could not be checked, on a proof that settles, is not offered to a node
  again, also when it is held for this wallet; `accept` goes on answering `not_yet` for its box with nothing to say
  it was refused. No test reaches that case. Over the peer protocol, stored bytes that do not read as a transaction
  are deleted, where the REST path sets them aside; and a carrier deletes a payment one of whose coins is absent at
  a settled height.
- The new refusal is answered in words: `pay` gives it the code of a failure and not `not_yet`.
- A file left half written in the outbox by a crash holds one of its eight places. Sums of a wallet's held coins and
  of `boxes` are added without a check for overflow, as the one in a signing request was before finding 80. Only the
  boxes a wallet file holds are respelt, not the ids it expects, has given up or has seen undone, and where a file
  held one box under two spellings the record in capitals is dropped without its fields being compared. Asking a
  peer for one section twice waits the whole time allowed (no command does). Threads of 8 MiB on a 32-bit phone were
  run one call at a time, not side by side. The headers a peer sent are kept when a message of it cannot be read,
  and still lost when the connection drops.
- The fuzz target's exception for a feature the copy keeps as unknown is wider than the three cases its comment
  names (Grok); the tests in `tests/wire.rs`, in bytes worked by hand, are what holds the wallet there.
- *Seen on testnet and left.* With the checkpoint of 2026-12-14 no tip is heard on testnet: its difficulty fell from
  2,491 at the checkpoint to 1 within two weeks, under the floor the checkpoint sets (a 1024th of its own: 2). The
  build of 2026-12-15 does the same. A checkpoint taken after the fall sets no such floor, and does not bring
  testnet back. Run with the checkpoints this release carries (testnet at 704509, taken 2027-01-01): a first run
  links 1,915 headers to the checkpoint and refuses the tip as `below_pace`. Since 2026-12-22 testnet has made 325 to
  375 blocks a day at difficulty 1, by its well-known node; its pace is 1,920 a day, and a first run wants half of
  that since the checkpoint (finding 55). So an install with no chain kept cannot use testnet with this checkpoint
  while that lasts, nor with any taken since the pace fell. The rule is as it was.

**Tests:** three new: `nothing_is_paid_while_a_payment_given_up_has_its_only_coins_in_one_that_still_waits`,
`a_box_named_twice_or_again_in_capitals_on_a_command_line_is_one_box` and
`a_page_of_a_nodes_list_is_as_long_as_the_node_made_it_whatever_is_left_out_of_it`. Each is of the function that
decides, not of the command around it.
**Run** (`runs/2027-01-01-readings-before-0.0.3.txt`): the suite as CI runs it, on 1.101.0: 1288 passed, 0 failed, 7
ignored. Clippy with `-D warnings` and the format check are clean; the four crates check on Rust 1.89; the fuzz
crate type-checks. `cargo audit` exits 0 with one warning it allows (RUSTSEC-2026-0543, `chrono` unmaintained). The
rig, one recipe at a time on the two v6.0.8 jars: light-wallet and store-forward pass on the code as committed. An
earlier run of light-wallet, started twenty seconds after a build, failed: the second node was four blocks behind
the first, and the wallet would not pay from a box not yet under a tip the two agreed on. Run again with the machine
idle it passed. On mainnet from the build machine the program agreed a tip with five peers (two of them Rust nodes),
linked some 13,000 headers from the checkpoint, and was sent a NiPoPoW proof by nine, each refused for its age
alone: the proof the nodes keep ends under the checkpoint.
**Not run:** the new refusal through `send`, with a wallet file that holds a payment given up and one waiting: the
test is of the function. `boxes` and `receive --pools` end to end after the change (the reader ran them before it).
The case of a carried payment that could not be checked, on the rig or in a test. The fuzz targets after these
changes, which alter no reader of a peer's bytes. A phone. The rig's other three recipes (run on finding 81's code).
The readers' own measurements. Rust 1.98.1.
