//! Tests of the wallet's commands and their parts: no network, wallets under the system's temporary directory.

use super::*;
use ergo_lib::chain::ergo_box::box_builder::ErgoBoxCandidateBuilder;
use ergo_lib::chain::transaction::Transaction;
use ergotree_ir::chain::ergo_box::box_value::BoxValue;
use ergotree_ir::chain::tx_id::TxId;
use sigma_ser::ScorexSerializable;

// the BIP-39 test vector for sixteen zero bytes of entropy
const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ERG: u64 = 1_000_000_000;
const FEE: u64 = 1_100_000;

fn address(i: u64) -> Address {
    Address::P2Pk(key_at(PHRASE, i).unwrap().public_image())
}
fn text(a: &Address) -> String {
    AddressEncoder::new(NetworkPrefix::Mainnet).address_to_str(a)
}

/// A state directory with a wallet of the test phrase (its first address only), one box of ten ERG that the
/// wallet tracks, and ten headers to sign under. No node is involved: the box exists nowhere else.
fn state(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("tachys-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.to_string_lossy().to_string();
    let header = crate::network::checkpoint_header();
    let bytes = header.scorex_serialize_bytes().unwrap();
    let mut chain = vec![];
    for _ in 0..10 {
        chain.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        chain.extend_from_slice(&bytes);
    }
    std::fs::write(format!("{dir}/agreed-chain.bin"), chain).unwrap();
    let me = address(0);
    let candidate = ErgoBoxCandidateBuilder::new(
        BoxValue::try_from(10 * ERG).unwrap(),
        me.script().unwrap(),
        header.height - 100,
    )
    .build()
    .unwrap();
    let b = ErgoBox::from_box_candidate(&candidate, TxId::zero(), 0).unwrap();
    let mut boxes = serde_json::Map::new();
    boxes.insert(String::from(b.box_id()), serde_json::json!({ "value": 10 * ERG, "confirmed_at": 1, "bytes": hex(&b.sigma_serialize_bytes().unwrap()) }));
    let w = serde_json::json!({ "name": "test", "address": text(&me), "address_list": [text(&me)], "birthday": 0, "mnemonic": PHRASE, "boxes": boxes });
    std::fs::write(format!("{dir}/wallet.json"), w.to_string()).unwrap();
    dir
}

/// `tachys wallet REST --state STATE`, as the command line would run it, short of printing a refusal and stopping.
fn run(state: &str, rest: &[&str]) -> Result<(), String> {
    let args: Vec<String> = ["tachys", "wallet"]
        .iter()
        .chain(rest)
        .chain(&["--state", state])
        .map(|s| s.to_string())
        .collect();
    let c = Ctx::new(&args).map_err(|f| f.text().to_string())?;
    let o = open(&c).map_err(|f| f.text().to_string())?;
    (if c.sub == "request" {
        cmd_request(&c, o)
    } else {
        cmd_send(&c, o)
    })
    .map_err(|f| f.text().to_string())
}
fn signed(state: &str) -> Option<Transaction> {
    serde_json::from_str(&std::fs::read_to_string(format!("{state}/last-tx.json")).ok()?).ok()
}

fn token(n: u8, amount: u64) -> Token {
    Token {
        token_id: TokenId::from(ergo_chain_types::Digest32::from([n; 32])),
        amount: TokenAmount::try_from(amount).unwrap(),
    }
}
fn candidate(value: u64, tree: &ErgoTree, tokens: &[Token]) -> ErgoBoxCandidate {
    let mut b = ErgoBoxCandidateBuilder::new(BoxValue::try_from(value).unwrap(), tree.clone(), 1);
    for t in tokens {
        b.add_token(*t);
    }
    b.build().unwrap()
}
fn boxed(value: u64, tree: &ErgoTree, tokens: &[Token], index: u16) -> ErgoBox {
    ErgoBox::from_box_candidate(&candidate(value, tree, tokens), TxId::zero(), index).unwrap()
}
fn fee_script() -> ErgoTree {
    ErgoTree::sigma_parse_bytes(&unhex(&fee_tree_hex()).unwrap()).unwrap()
}
fn id_of(t: Token) -> String {
    String::from(t.token_id)
}

#[test]
fn what_leaves_the_wallet_is_what_its_boxes_put_in_less_what_comes_back() {
    let enc = AddressEncoder::new(NetworkPrefix::Mainnet);
    let (mine, payee, other) = (
        [address(0).script().unwrap(), address(1).script().unwrap()],
        address(5),
        address(6),
    );
    // two boxes of ours at two of our addresses go in, with 100 of one token and 7 of another
    let spent = [
        boxed(10 * ERG, &mine[0], &[token(1, 100)], 0),
        boxed(3 * ERG, &mine[1], &[token(2, 7)], 1),
    ];
    // 2 ERG and 40 of the first token to a payee, the fee, and the rest back to our first address, less 2 of the second token (burned)
    let outs = [
        candidate(2 * ERG, &payee.script().unwrap(), &[token(1, 40)]),
        candidate(FEE, &fee_script(), &[]),
        candidate(11 * ERG - FEE, &mine[0], &[token(1, 60), token(2, 5)]),
    ];
    let (nano, tokens, payees) = leaves_wallet(&spent, &outs, &mine, None, &enc);
    assert_eq!(nano, 2 * ERG + FEE, "what the payee gets and the fee");
    assert_eq!(
        tokens,
        [(id_of(token(1, 1)), 40), (id_of(token(2, 1)), 2)]
            .into_iter()
            .collect(),
        "tokens paid and tokens burned both leave"
    );
    assert_eq!(
        payees,
        vec![text(&payee)],
        "the fee is not a payee, nor is our own address"
    );
    // nothing but change: only the fee leaves, no token and no payee
    let (nano, tokens, payees) = leaves_wallet(
        &spent,
        &[
            candidate(FEE, &fee_script(), &[]),
            candidate(13 * ERG - FEE, &mine[1], &[token(1, 100), token(2, 7)]),
        ],
        &mine,
        None,
        &enc,
    );
    assert_eq!((nano, tokens.len(), payees.len()), (FEE, 0, 0));
    // a box of someone else's among those spent puts in nothing of ours, and what goes back to them is a payee's
    let theirs = boxed(4 * ERG, &other.script().unwrap(), &[token(3, 9)], 2);
    let with_theirs = [spent[0].clone(), theirs];
    let outs = [
        candidate(4 * ERG, &other.script().unwrap(), &[token(3, 9)]),
        candidate(FEE, &fee_script(), &[]),
        candidate(10 * ERG - FEE, &mine[0], &[token(1, 100)]),
    ];
    let (nano, tokens, payees) = leaves_wallet(&with_theirs, &outs, &mine, None, &enc);
    assert_eq!((nano, tokens.len(), payees), (FEE, 0, vec![text(&other)]));
    // each payee is named once, however many boxes it is paid in
    let outs = [
        candidate(ERG, &payee.script().unwrap(), &[]),
        candidate(ERG, &payee.script().unwrap(), &[]),
        candidate(ERG, &other.script().unwrap(), &[]),
        candidate(10 * ERG, &mine[0], &[token(1, 100), token(2, 7)]),
    ];
    let (nano, _, payees) = leaves_wallet(&spent, &outs, &mine, None, &enc);
    assert_eq!((nano, payees), (3 * ERG, vec![text(&payee), text(&other)]));
}

#[test]
fn only_the_offer_box_a_token_fee_puts_back_is_not_a_payee() {
    let enc = AddressEncoder::new(NetworkPrefix::Mainnet);
    let mine = [address(0).script().unwrap()];
    // a stand-in for the offer's contract: all that is read of it is that the box put back is under the same script
    let (offer_script, payee) = (address(7).script().unwrap(), address(5));
    let offer = boxed(5 * ERG, &offer_script, &[token(4, 10)], 3);
    let spent = [boxed(ERG / 2, &mine[0], &[token(4, 50)], 0), offer.clone()];
    let told = |at: i32| {
        let mut e = ContextExtension::empty();
        e.values.insert(0, Constant::from(at));
        (offer.box_id(), e)
    };
    // the payee, the offer put back with less ERG and 3 more of the token, the fee, our change
    let outs = |back: u64, also: Option<u64>| {
        let mut o = vec![
            candidate(ERG, &payee.script().unwrap(), &[]),
            candidate(back, &offer_script, &[token(4, 13)]),
            candidate(FEE, &fee_script(), &[]),
            candidate(1_000_000, &mine[0], &[token(4, 47)]),
        ];
        if let Some(v) = also {
            o.push(candidate(v, &offer_script, &[]));
        }
        o
    };
    let (nano, tokens, payees) =
        leaves_wallet(&spent, &outs(4 * ERG, None), &mine, Some(&told(1)), &enc);
    assert_eq!(
        nano,
        ERG / 2 - 1_000_000,
        "all the ERG we put in but the change"
    );
    assert_eq!(
        tokens,
        [(id_of(token(4, 1)), 3)].into_iter().collect(),
        "the token units the fee cost still leave"
    );
    assert_eq!(
        payees,
        vec![text(&payee)],
        "the offer put back is the fee's other half, not a payee"
    );
    let under_offer = text(&Address::recreate_from_ergo_tree(&offer_script).unwrap());
    // a second box under the offer's script is a payee
    assert_eq!(
        leaves_wallet(
            &spent,
            &outs(4 * ERG, Some(ERG)),
            &mine,
            Some(&told(1)),
            &enc
        )
        .2,
        vec![text(&payee), under_offer.clone()]
    );
    // so is the box put back if it holds more ERG than the offer had: that ERG would be ours
    assert_eq!(
        leaves_wallet(
            &spent,
            &outs(5 * ERG + 1, None),
            &mine,
            Some(&told(1)),
            &enc
        )
        .2,
        vec![text(&payee), under_offer.clone()]
    );
    // and a box under that script the contract is not told is its own, or with no offer spent at all
    assert_eq!(
        leaves_wallet(&spent, &outs(4 * ERG, None), &mine, Some(&told(0)), &enc).2,
        vec![text(&payee), under_offer.clone()]
    );
    assert_eq!(
        leaves_wallet(
            &spent[..1],
            &outs(4 * ERG, None),
            &mine,
            Some(&told(1)),
            &enc
        )
        .2,
        vec![text(&payee), under_offer.clone()]
    );
    assert_eq!(
        leaves_wallet(&spent, &outs(4 * ERG, None), &mine, None, &enc).2,
        vec![text(&payee), under_offer]
    );
}

#[test]
fn a_payment_pays_the_payee_and_the_fee_and_returns_the_rest() {
    let st = state("send");
    let (me, payee) = (address(0).script().unwrap(), address(1));
    run(
        &st,
        &["send", "--to", &text(&payee), "--nanoerg", "2000000000"],
    )
    .unwrap();
    let tx = signed(&st).expect("a signed transaction is written");
    assert_eq!(tx.inputs.len(), 1);
    let to = |tree: &ErgoTree| -> Vec<u64> {
        tx.outputs
            .iter()
            .filter(|o| &o.ergo_tree == tree)
            .map(|o| *o.value.as_u64())
            .collect()
    };
    assert_eq!(
        to(&payee.script().unwrap()),
        vec![2 * ERG],
        "the payee gets what was asked"
    );
    assert_eq!(to(&me), vec![8 * ERG - FEE], "the rest comes back");
    let fee: Vec<u64> = tx
        .outputs
        .iter()
        .filter(|o| {
            o.ergo_tree
                .sigma_serialize_bytes()
                .map(|b| hex(&b))
                .unwrap_or_default()
                == fee_tree_hex()
        })
        .map(|o| *o.value.as_u64())
        .collect();
    assert_eq!(fee, vec![FEE]);
    assert_eq!(tx.outputs.len(), 3, "and nothing else is paid");
    // signed, not sent: the wallet still counts its box
    let w =
        crate::walletfile::parse(&std::fs::read_to_string(format!("{st}/wallet.json")).unwrap())
            .unwrap();
    assert_eq!(tracked_count(&w), 1);
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_refusal_is_handed_back_and_nothing_is_signed() {
    let st = state("refusals");
    let payee = text(&address(1));
    let refused = |rest: &[&str]| run(&st, rest).expect_err("refused");
    assert!(
        refused(&["send", "--to", "nonsense", "--nanoerg", "1000000000"]).contains("--to is not a")
    );
    assert!(
        refused(&["send", "--to", &payee, "--nanoerg", "99000000000"]).contains("box selection")
    );
    assert!(refused(&[
        "send",
        "--to",
        &payee,
        "--nanoerg",
        "1000000000",
        "--pay",
        "nonsense:5"
    ])
    .contains("--pay wants"));
    assert!(refused(&[
        "send",
        "--to",
        &payee,
        "--nanoerg",
        "1000000000",
        "--also-token",
        "nonsense:0"
    ])
    .contains("--also-token wants"));
    assert!(refused(&[
        "send",
        "--to",
        &payee,
        "--nanoerg",
        "1000000000",
        "--babel",
        "nonsense"
    ])
    .contains("--babel wants"));
    assert!(refused(&["consolidate"]).contains("fewer than two boxes"));
    assert!(refused(&["burn"]).contains("burn needs --token"));
    assert!(refused(&["request", "--code", "nonsense"]).contains("not an ergopay"));
    assert!(refused(&["request", "--code", "ergopay:AAAA"]).contains("does not hold a transaction"));
    assert!(signed(&st).is_none());
    let _ = std::fs::remove_dir_all(&st);
}

/// `--pay` and `--also-token` were read with `filter_map` over the word after each, so one given last, with no
/// value, was dropped: the payment was signed without that payee or token, and the command said yes. Each is
/// refused now, as any option without its value is, and nothing is signed.
#[test]
fn a_pay_or_also_token_given_last_with_no_value_is_refused() {
    let st = state("no-value");
    let payee = text(&address(1));
    // `run` puts `--state` last; here the option itself must be the last word
    let last_word = |last: &str| -> Result<(), String> {
        let args: Vec<String> = [
            "tachys",
            "wallet",
            "send",
            "--state",
            &st,
            "--to",
            &payee,
            "--nanoerg",
            "1000000000",
            last,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let c = Ctx::new(&args).map_err(|f| f.text().to_string())?;
        let o = open(&c).map_err(|f| f.text().to_string())?;
        cmd_send(&c, o).map_err(|f| f.text().to_string())
    };
    for last in ["--pay", "--also-token"] {
        let e = last_word(last).expect_err("refused");
        assert!(e.contains(&format!("{last} needs a value")), "{last}: {e}");
        assert!(signed(&st).is_none(), "{last}: nothing is signed");
    }
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_wallet_file_that_cannot_be_read_is_not_no_wallet() {
    let st = state("damaged");
    let args = ["tachys", "wallet", "new", "--state", st.as_str()].map(String::from);
    let c = |_: &str| Ctx::new(&args).unwrap();
    assert!(matches!(c(&st).read(), Ok(Some(_))));
    // cut short, as a crash or a full disk leaves it: the phrase may still be in there
    let whole = std::fs::read_to_string(format!("{st}/wallet.json")).unwrap();
    for damaged in [&whole[..whole.len() / 2], "", "[]", "null"] {
        std::fs::write(format!("{st}/wallet.json"), damaged).unwrap();
        assert!(
            c(&st).read().unwrap_err().contains("was not touched"),
            "{damaged:?}"
        );
    }
    std::fs::remove_file(format!("{st}/wallet.json")).unwrap();
    assert_eq!(c(&st).read(), Ok(None), "only a missing file is no wallet");
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn the_boxes_a_payment_creates_are_read_from_what_was_signed() {
    let st = state("outputs");
    let (me, payee) = (address(0).script().unwrap(), address(1));
    run(
        &st,
        &["send", "--to", &text(&payee), "--nanoerg", "2000000000"],
    )
    .unwrap();
    let tx = signed(&st).unwrap();
    let mut w = WalletFile::default();
    note_pending(
        &mut w,
        &tx,
        &std::fs::read_to_string(format!("{st}/last-tx.json")).unwrap(),
    );
    let outs = outputs_of(&w.pending[0], std::slice::from_ref(&me));
    assert_eq!(outs.len(), 3);
    for (o, (id, ours)) in tx.outputs.iter().zip(&outs) {
        assert_eq!(*id, String::from(o.box_id()));
        assert_eq!(*ours, o.ergo_tree == me, "only the change is ours");
    }
    assert_eq!(outs.iter().filter(|x| x.1).count(), 1);
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_payment_after_one_given_up_spends_one_of_its_coins() {
    let st = state("released");
    let (me, payee) = (address(0), text(&address(1)));
    // a second, larger box beside the first: box selection alone would take it and leave the first untouched
    let path = format!("{st}/wallet.json");
    let mut w = crate::walletfile::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let small = w.boxes.keys().next().unwrap().clone();
    // box selection takes the box with the greatest id first, and the first box's id moves with the release
    // checkpoint (it is created a hundred blocks below it): the large box is one whose id is the greater
    let big = (1u16..)
        .map(|i| {
            ErgoBox::from_box_candidate(
                &ErgoBoxCandidateBuilder::new(
                    BoxValue::try_from(50 * ERG).unwrap(),
                    me.script().unwrap(),
                    1,
                )
                .build()
                .unwrap(),
                TxId::zero(),
                i,
            )
            .unwrap()
        })
        .find(|b| String::from(b.box_id()) > small)
        .unwrap();
    w.boxes.insert(
        String::from(big.box_id()),
        TrackedBox {
            value: 50 * ERG,
            confirmed_at: Some(1),
            bytes: hex(&big.sigma_serialize_bytes().unwrap()),
            ..Default::default()
        },
    );
    std::fs::write(&path, crate::walletfile::text(&w).unwrap()).unwrap();
    let spends = |st: &str| -> Vec<String> {
        signed(st)
            .unwrap()
            .inputs
            .iter()
            .map(|i| String::from(i.box_id))
            .collect()
    };
    // with nothing given up, the large box alone pays
    run(&st, &["send", "--to", &payee, "--nanoerg", "1000000000"]).unwrap();
    assert_eq!(spends(&st), vec![String::from(big.box_id())]);
    // an earlier payment spent the small box, was never included, and was given up: its signed transaction is still
    // out there and still valid. The next payment must spend that box too, so that only one of the two can confirm
    w.done.push(Done {
        tx: "aa".repeat(32),
        inputs: vec![small.clone()],
        result: "not included".into(),
        ..Default::default()
    });
    std::fs::write(&path, crate::walletfile::text(&w).unwrap()).unwrap();
    run(&st, &["send", "--to", &payee, "--nanoerg", "1000000000"]).unwrap();
    let ins = spends(&st);
    assert!(
        ins.contains(&small),
        "the coin of the payment given up is spent: {ins:?}"
    );
    // and nothing is lost by it: what went in comes back, less the payment and the fee
    let tx = signed(&st).unwrap();
    let back: u64 = tx
        .outputs
        .iter()
        .filter(|o| o.ergo_tree == me.script().unwrap())
        .map(|o| *o.value.as_u64())
        .sum();
    assert_eq!(back, 60 * ERG - ERG - FEE);
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_box_id_has_one_spelling_however_it_was_given() {
    let id = "ab".repeat(32);
    assert_eq!(as_box_id(&id), Some(id.clone()));
    assert_eq!(as_box_id(&"AB".repeat(32)), Some(id.clone()));
    assert_eq!(as_box_id(&"aB".repeat(32)), Some(id.clone()));
    // not an id: too short, too long, not hex
    for not in ["", &"ab".repeat(31), &"ab".repeat(33), &"zz".repeat(32)] {
        assert_eq!(as_box_id(not), None, "{not:?}");
    }
    // a list as a node or a payer may give it: each box once, in the order they came, and what is not an id left
    // for the proof to refuse by name
    let other = "01".repeat(32);
    let mut ids = vec![
        "AB".repeat(32),
        other.clone(),
        id.clone(),
        "not an id".to_string(),
        "aB".repeat(32),
        other.to_uppercase(),
    ];
    one_spelling(&mut ids);
    assert_eq!(ids, [id, other, "not an id".to_string()]);
}

#[test]
fn a_box_named_twice_or_again_in_capitals_on_a_command_line_is_one_box() {
    let (a, b) = ("ab".repeat(32), "01".repeat(32));
    let given = format!("{a}, {}, {b},{a},,{}", a.to_uppercase(), b.to_uppercase());
    assert_eq!(settle::ids_given(&given), [a, b]);
    assert!(settle::ids_given("").is_empty());
}

#[test]
fn a_page_of_a_nodes_list_is_as_long_as_the_node_made_it_whatever_is_left_out_of_it() {
    let id = "ab".repeat(32);
    let entries: Vec<serde_json::Value> = serde_json::from_str(&format!(
        r#"[{{"boxId":"{}"}},{{"boxId":"not an id"}},{{"other":1}}]"#,
        id.to_uppercase()
    ))
    .unwrap();
    assert_eq!(settle::page_ids(&entries), (vec![id], 3));
}

#[test]
fn nothing_is_paid_while_a_payment_given_up_has_its_only_coins_in_one_that_still_waits() {
    use crate::walletfile::Pending;
    let done = |tx: &str, result: &str, inputs: &[&str]| Done {
        tx: tx.into(),
        watch: String::new(),
        inputs: inputs.iter().map(|i| i.to_string()).collect(),
        result: result.into(),
        seen_at: 0,
        other: Default::default(),
    };
    let waiting = |inputs: &[&str]| Pending {
        inputs: inputs.iter().map(|i| i.to_string()).collect(),
        ..Default::default()
    };
    let coin = |i: u16| {
        ErgoBox::from_box_candidate(
            &ErgoBoxCandidateBuilder::new(
                BoxValue::try_from(ERG).unwrap(),
                address(0).script().unwrap(),
                1,
            )
            .build()
            .unwrap(),
            TxId::zero(),
            i,
        )
        .unwrap()
    };
    let (a, b) = (coin(1), coin(2));
    let (ia, ib) = (String::from(a.box_id()), String::from(b.box_id()));
    let given_up = [done("aa", "not included", &[&ia])];
    // its coin is one the wallet can spend: the next payment spends it, and the rule is the old one
    assert_eq!(
        given_up_behind_a_waiting_payment(&given_up, &[], std::slice::from_ref(&a)),
        None
    );
    // its coin is gone and nothing waits on it: it was spent in the chain, and the payment given up is dead
    assert_eq!(
        given_up_behind_a_waiting_payment(&given_up, &[waiting(&[&ib])], std::slice::from_ref(&b)),
        None
    );
    // its coin is held by a payment that still waits: it can confirm yet, and a payment from `b` would not stop it
    assert_eq!(
        given_up_behind_a_waiting_payment(&given_up, &[waiting(&[&ia])], std::slice::from_ref(&b)),
        Some("aa")
    );
    // one of two coins still to hand: the next payment spends that one, so it is not refused
    let two = [done("bb", "not included", &[&ia, &ib])];
    assert_eq!(
        given_up_behind_a_waiting_payment(&two, &[waiting(&[&ia])], std::slice::from_ref(&b)),
        None
    );
    // a payment that confirmed or lost its coins is no concern, whatever waits
    for settled in ["confirmed", "coins spent"] {
        assert_eq!(
            given_up_behind_a_waiting_payment(
                &[done("cc", settled, &[&ia])],
                &[waiting(&[&ia])],
                &[]
            ),
            None
        );
    }
}

#[test]
fn a_payment_after_two_given_up_spends_a_coin_of_each() {
    let st = state("released-two");
    let (me, payee) = (address(0), text(&address(1)));
    let path = format!("{st}/wallet.json");
    let mut w = crate::walletfile::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let first = w.boxes.keys().next().unwrap().clone();
    // as new as the wallet's first box: a box made long ago is spent by every payment anyway, to renew it
    let new = ErgoBox::sigma_parse_bytes(&crate::util::unhex(&w.boxes[&first].bytes).unwrap())
        .unwrap()
        .creation_height;
    let made = |erg: u64, i: u16, height: u32| {
        ErgoBox::from_box_candidate(
            &ErgoBoxCandidateBuilder::new(
                BoxValue::try_from(erg * ERG).unwrap(),
                me.script().unwrap(),
                height,
            )
            .build()
            .unwrap(),
            TxId::zero(),
            i,
        )
        .unwrap()
    };
    // a large box that box selection takes alone (the greatest id goes first), and a small one below it
    let big = (1u16..)
        .map(|i| made(50, i, 1))
        .find(|b| String::from(b.box_id()) > first)
        .unwrap();
    let second = (1u16..)
        .map(|i| made(5, i, new))
        .find(|b| String::from(b.box_id()) < String::from(big.box_id()))
        .unwrap();
    for b in [&big, &second] {
        w.boxes.insert(
            String::from(b.box_id()),
            TrackedBox {
                value: *b.value.as_u64(),
                confirmed_at: Some(1),
                bytes: hex(&b.sigma_serialize_bytes().unwrap()),
                ..Default::default()
            },
        );
    }
    // two earlier payments, each of one coin, each never included and given up: both are still out there and valid
    for (tx, coin) in [("aa", first.clone()), ("bb", String::from(second.box_id()))] {
        w.done.push(Done {
            tx: tx.repeat(32),
            inputs: vec![coin],
            result: "not included".into(),
            ..Default::default()
        });
    }
    std::fs::write(&path, crate::walletfile::text(&w).unwrap()).unwrap();
    run(&st, &["send", "--to", &payee, "--nanoerg", "1000000000"]).unwrap();
    let tx = signed(&st).unwrap();
    let ins: Vec<String> = tx.inputs.iter().map(|i| String::from(i.box_id)).collect();
    // a coin of each: with a coin of one only (as it was until finding 80), the other could still confirm beside this
    assert!(
        ins.contains(&first) && ins.contains(&String::from(second.box_id())),
        "a coin of each payment given up is spent: {ins:?}"
    );
    // and nothing is lost by it: what went in comes back, less the payment and the fee
    let back: u64 = tx
        .outputs
        .iter()
        .filter(|o| o.ergo_tree == me.script().unwrap())
        .map(|o| *o.value.as_u64())
        .sum();
    assert_eq!(back, 65 * ERG - ERG - FEE);
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_box_only_one_node_has_shown_is_not_spent() {
    let st = state("seen");
    let path = format!("{st}/wallet.json");
    let mut w = crate::walletfile::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    // the wallet's one box, as a proof above the agreed tip leaves it: tracked, and not confirmed
    for b in w.boxes.values_mut() {
        b.confirmed_at = None;
    }
    std::fs::write(&path, crate::walletfile::text(&w).unwrap()).unwrap();
    let e = run(
        &st,
        &[
            "send",
            "--to",
            &text(&address(1)),
            "--nanoerg",
            "1000000000",
        ],
    )
    .unwrap_err();
    assert!(
        e.contains("confirmed under a tip the peers agree on"),
        "{e}"
    );
    assert!(signed(&st).is_none());
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_spending_policy_holds_what_send_signs() {
    let st = state("policy");
    let (payee, stranger) = (text(&address(1)), text(&address(2)));
    std::fs::write(policy::path(&st), serde_json::json!({ "max_per_payment_nanoerg": ERG / 2, "max_per_day_nanoerg": ERG, "allowed_payees": [payee] }).to_string()).unwrap();
    let send =
        |to: &str, nano: u64| run(&st, &["send", "--to", to, "--nanoerg", &nano.to_string()]);
    assert!(
        send(&payee, ERG / 10)
            .unwrap_err()
            .contains("no payments log"),
        "a policy with no log to count in allows nothing"
    );
    std::fs::write(policy::log_path(&st), "").unwrap();
    assert!(send(&payee, ERG)
        .unwrap_err()
        .contains("over the per-payment limit"));
    assert!(
        send(&payee, ERG / 2)
            .unwrap_err()
            .contains("over the per-payment limit"),
        "the fee counts"
    );
    assert!(send(&stranger, ERG / 10)
        .unwrap_err()
        .contains("not on the policy's list of payees"));
    assert!(signed(&st).is_none(), "nothing refused was signed");
    assert_eq!(
        std::fs::read_to_string(policy::log_path(&st)).unwrap(),
        "",
        "and nothing refused was counted"
    );
    send(&payee, ERG / 10).unwrap();
    assert!(signed(&st).is_some());
    let log = std::fs::read_to_string(policy::log_path(&st)).unwrap();
    let first: serde_json::Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(
        first["nanoerg"].as_u64(),
        Some(ERG / 10 + FEE),
        "what left the wallet, fee included, is on the log"
    );
    // the day's limit counts what was signed, sent or not
    send(&payee, ERG / 2 - FEE).unwrap();
    assert!(send(&payee, ERG / 2 - FEE)
        .unwrap_err()
        .contains("over the daily limit"));
    let _ = std::fs::remove_dir_all(&st);
}

/// A policy whose list of payees is under a name one letter short was a policy with no list: the stranger was paid.
#[test]
fn a_policy_with_a_rule_misspelt_signs_nothing() {
    let st = state("policy-misspelt");
    let (payee, stranger) = (text(&address(1)), text(&address(2)));
    std::fs::write(policy::path(&st), serde_json::json!({ "max_per_payment_nanoerg": ERG, "max_per_day_nanoerg": ERG, "allowed_payee": [payee] }).to_string()).unwrap();
    std::fs::write(policy::log_path(&st), "").unwrap();
    for to in [&stranger, &payee] {
        let refused = run(
            &st,
            &["send", "--to", to, "--nanoerg", &(ERG / 10).to_string()],
        )
        .unwrap_err();
        assert!(
            refused.contains("spending policy") && refused.contains("not a rule"),
            "{refused}"
        );
    }
    assert!(signed(&st).is_none(), "nothing was signed");
    assert_eq!(
        std::fs::read_to_string(policy::log_path(&st)).unwrap(),
        "",
        "and nothing counted"
    );
    let _ = std::fs::remove_dir_all(&st);
}

/// A signing request, as a page would hand it over: the box `state` tracks spent whole, back to the wallet's own
/// address in one output written as made at `made`.
fn request_back_at(made: u32) -> String {
    use base64::Engine;
    use ergo_lib::chain::transaction::reduced::reduce_tx;
    use ergo_lib::chain::transaction::UnsignedInput;
    let header = crate::network::checkpoint_header();
    let me = address(0);
    let tracked = ErgoBox::from_box_candidate(
        &ErgoBoxCandidateBuilder::new(
            BoxValue::try_from(10 * ERG).unwrap(),
            me.script().unwrap(),
            header.height - 100,
        )
        .build()
        .unwrap(),
        TxId::zero(),
        0,
    )
    .unwrap();
    let back = ErgoBoxCandidateBuilder::new(
        BoxValue::try_from(10 * ERG).unwrap(),
        me.script().unwrap(),
        made,
    )
    .build()
    .unwrap();
    let unsigned = UnsignedTransaction::new_from_vec(
        vec![UnsignedInput::new(
            tracked.box_id(),
            ContextExtension::empty(),
        )],
        vec![],
        vec![back],
    )
    .unwrap();
    let headers: [Header; 10] = vec![header.clone(); 10].try_into().unwrap();
    let ctx = ErgoStateContext::new(PreHeader::from(header), headers, Parameters::default());
    let reduced = reduce_tx(
        TransactionContext::new(unsigned, vec![tracked], vec![]).unwrap(),
        &ctx,
    )
    .unwrap();
    format!(
        "ergopay:{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(reduced.sigma_serialize_bytes().unwrap())
    )
}

/// Storage rent runs from the creation height written in a box, which the request's author chooses. A request
/// that handed the wallet's coins back in a box written as made years ago was signed without a word, and miners
/// could take rent from that box (the whole box, if it held less ERG than the rent) soon after, or at once.
#[test]
fn a_request_that_gives_coins_back_in_a_box_written_as_made_years_ago_is_shown_but_not_signed() {
    let st = state("rent-old");
    let now = crate::network::checkpoint_header().height;
    for made in [now - 900_000, 0] {
        let code = request_back_at(made);
        assert_eq!(
            run(&st, &["request", "--code", &code]),
            Ok(()),
            "it is read and shown"
        );
        let refused = run(&st, &["request", "--code", &code, "--sign"]).unwrap_err();
        assert!(
            refused.contains("storage rent") && refused.contains(&format!("made at {made}")),
            "{refused}"
        );
    }
    assert!(signed(&st).is_none(), "nothing was signed");
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_request_that_gives_coins_back_in_a_box_made_now_passes_the_storage_rent_check() {
    let st = state("rent-new");
    let now = crate::network::checkpoint_header().height;
    for made in [now, now - 700_000] {
        let refused = run(
            &st,
            &["request", "--code", &request_back_at(made), "--sign"],
        )
        .unwrap_err();
        // it goes on as far as sending, which needs a node this test has none of
        assert!(refused.contains("--sign needs --node"), "{refused}");
    }
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn a_request_is_not_signed_when_there_is_no_agreed_tip_to_measure_storage_rent_from() {
    let st = state("rent-no-tip");
    let now = crate::network::checkpoint_header().height;
    std::fs::remove_file(format!("{st}/agreed-chain.bin")).unwrap();
    let code = request_back_at(now);
    assert_eq!(
        run(&st, &["request", "--code", &code]),
        Ok(()),
        "it is still read and shown"
    );
    let refused = run(&st, &["request", "--code", &code, "--sign"]).unwrap_err();
    assert!(refused.contains("no agreed chain tip"), "{refused}");
    let _ = std::fs::remove_dir_all(&st);
}

/// Puts beside what `state` tracks a box of `value` made at `made`, holding `tokens`, and with an id below `below` if
/// one is given (box selection takes the greatest id first). Answers its id.
fn put_box(st: &str, value: u64, made: u32, tokens: &[Token], below: Option<&str>) -> String {
    let path = format!("{st}/wallet.json");
    let mut w = crate::walletfile::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let b = (1u16..)
        .map(|i| {
            let mut c = ErgoBoxCandidateBuilder::new(
                BoxValue::try_from(value).unwrap(),
                address(0).script().unwrap(),
                made,
            );
            for t in tokens {
                c.add_token(*t);
            }
            ErgoBox::from_box_candidate(&c.build().unwrap(), TxId::zero(), i).unwrap()
        })
        .find(|b| below.is_none_or(|x| String::from(b.box_id()).as_str() < x))
        .unwrap();
    let id = String::from(b.box_id());
    w.boxes.insert(
        id.clone(),
        TrackedBox {
            value,
            tokens: tokens.len(),
            assets: tokens
                .iter()
                .map(|t| Asset {
                    id: String::from(t.token_id),
                    amount: *t.amount.as_u64(),
                })
                .collect(),
            confirmed_at: Some(1),
            bytes: hex(&b.sigma_serialize_bytes().unwrap()),
            ..Default::default()
        },
    );
    std::fs::write(&path, crate::walletfile::text(&w).unwrap()).unwrap();
    id
}

/// A wallet used once a year lost nothing to the payment, but could lose a box to storage rent between payments:
/// nothing ever spent a box that box selection did not need.
#[test]
fn a_payment_also_spends_the_boxes_near_storage_rent_and_gives_them_straight_back() {
    let st = state("rent-renew");
    let now = crate::network::checkpoint_header().height;
    let fresh =
        crate::walletfile::parse(&std::fs::read_to_string(format!("{st}/wallet.json")).unwrap())
            .unwrap()
            .boxes
            .keys()
            .next()
            .unwrap()
            .clone();
    // an old box with a token, whose id comes after the fresh box's: the fresh box alone pays
    let old = put_box(&st, ERG / 10, now - 900_000, &[token(7, 5)], Some(&fresh));
    run(
        &st,
        &[
            "send",
            "--to",
            &text(&address(1)),
            "--nanoerg",
            &ERG.to_string(),
        ],
    )
    .unwrap();
    let tx = signed(&st).unwrap();
    let ins: Vec<String> = tx.inputs.iter().map(|i| String::from(i.box_id)).collect();
    assert_eq!(
        ins,
        vec![fresh, old.clone()],
        "the payment, then the old box"
    );
    let me = address(0).script().unwrap();
    // given back as it was, in a box made now (as a payment writes it: `made_height`)
    let back: Vec<_> = tx
        .outputs
        .iter()
        .filter(|o| o.ergo_tree == me && *o.value.as_u64() == ERG / 10)
        .collect();
    assert_eq!(back.len(), 1, "its own box of change");
    assert_eq!(back[0].creation_height, now - send::MADE_BEHIND);
    assert_eq!(
        back[0].tokens.as_ref().map(|t| t.as_vec().clone()),
        Some(vec![token(7, 5)])
    );
    assert_eq!(
        tx.outputs
            .iter()
            .filter(|o| o.ergo_tree != me)
            .map(|o| *o.value.as_u64())
            .sum::<u64>(),
        ERG + FEE,
        "nothing more leaves"
    );
    let _ = std::fs::remove_dir_all(&st);
}

/// A node takes a payment only if none of its boxes claims a height above the node's next block, and a node knows a
/// header before it has applied the block. Written at the newest header's height, a payment was refused as
/// malformed by a node three blocks behind (the rig, 2026-12-31). Every box of it is written a few blocks under.
#[test]
fn a_payment_is_written_as_made_a_few_blocks_under_the_newest_header_so_a_node_behind_takes_it() {
    let st = state("made-under");
    let now = crate::network::checkpoint_header().height;
    run(
        &st,
        &[
            "send",
            "--to",
            &text(&address(1)),
            "--nanoerg",
            &ERG.to_string(),
        ],
    )
    .unwrap();
    let tx = signed(&st).unwrap();
    assert_eq!(tx.outputs.len(), 3, "the payee's, the change and the fee");
    for o in tx.outputs.iter() {
        assert_eq!(o.creation_height, now - send::MADE_BEHIND);
    }
    let _ = std::fs::remove_dir_all(&st);
}

/// The chain refuses a box written as made before a coin it spends. A coin newer than the few blocks a payment
/// steps back sets the height, for every box of the payment.
#[test]
fn a_payment_is_never_written_as_made_before_a_coin_it_spends() {
    for (name, made) in [("made-coin-1", 1u32), ("made-coin-0", 0)] {
        let st = state(name);
        let now = crate::network::checkpoint_header().height;
        let fresh = put_box(&st, 5 * ERG, now - made, &[], None);
        // more than either box holds: both are spent
        run(
            &st,
            &[
                "send",
                "--to",
                &text(&address(1)),
                "--nanoerg",
                &(12 * ERG).to_string(),
            ],
        )
        .unwrap();
        let tx = signed(&st).unwrap();
        assert!(tx.inputs.iter().any(|i| String::from(i.box_id) == fresh));
        assert_eq!(tx.inputs.len(), 2);
        for o in tx.outputs.iter() {
            assert_eq!(o.creation_height, now - made, "a coin made {made} back");
        }
        let _ = std::fs::remove_dir_all(&st);
    }
}

#[test]
fn the_height_a_payment_is_written_at_is_under_the_newest_header_and_not_under_a_coin_spent() {
    let b = send::MADE_BEHIND;
    assert_eq!(send::made_height(1000, [900, 10].into_iter()), 1000 - b);
    assert_eq!(send::made_height(1000, [900, 999].into_iter()), 999);
    assert_eq!(send::made_height(1000, [1000 - b].into_iter()), 1000 - b);
    assert_eq!(send::made_height(1000, std::iter::empty()), 1000 - b);
    // a chain younger than the step back
    assert_eq!(send::made_height(2, [1].into_iter()), 1);
    assert_eq!(send::made_height(2, std::iter::empty()), 0);
    // a coin that claims more than the newest header: the chain's rule is kept, and a node decides
    assert_eq!(send::made_height(1000, [1003].into_iter()), 1003);
}

#[test]
fn a_payment_spends_no_extra_box_when_none_is_near_storage_rent() {
    let st = state("rent-none");
    let now = crate::network::checkpoint_header().height;
    put_box(&st, ERG / 10, now - 700_000, &[], None);
    run(
        &st,
        &[
            "send",
            "--to",
            &text(&address(1)),
            "--nanoerg",
            &(ERG / 20).to_string(),
        ],
    )
    .unwrap();
    assert_eq!(signed(&st).unwrap().inputs.len(), 1);
    let _ = std::fs::remove_dir_all(&st);
}

/// Consolidating wanted two boxes, so a wallet with one old box had no way to renew it but paying itself.
#[test]
fn one_box_near_storage_rent_is_renewed_by_consolidating_and_a_fresh_one_is_not() {
    let st = state("rent-one");
    assert!(run(&st, &["consolidate"])
        .unwrap_err()
        .contains("fewer than two boxes"));
    let path = format!("{st}/wallet.json");
    let mut w = crate::walletfile::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    w.boxes.clear();
    std::fs::write(&path, crate::walletfile::text(&w).unwrap()).unwrap();
    let now = crate::network::checkpoint_header().height;
    let old = put_box(&st, 10 * ERG, now - 1_000_000, &[], None);
    run(&st, &["consolidate"]).unwrap();
    let tx = signed(&st).unwrap();
    assert_eq!(
        tx.inputs
            .iter()
            .map(|i| String::from(i.box_id))
            .collect::<Vec<_>>(),
        vec![old]
    );
    assert!(tx
        .outputs
        .iter()
        .any(|o| o.ergo_tree == address(0).script().unwrap()
            && *o.value.as_u64() == 10 * ERG - FEE
            && o.creation_height == now - send::MADE_BEHIND));
    let _ = std::fs::remove_dir_all(&st);
}

#[test]
fn the_boxes_near_storage_rent_are_listed_nearest_first_and_each_is_marked_with_when_it_is_open_to_it(
) {
    let st = state("rent-list");
    let now = crate::network::checkpoint_header().height;
    let a = put_box(&st, ERG, now - 1_000_000, &[], None);
    let b = put_box(&st, ERG, now - 1_051_300, &[], None);
    put_box(&st, ERG, now - 700_000, &[], None);
    let mut w =
        crate::walletfile::parse(&std::fs::read_to_string(format!("{st}/wallet.json")).unwrap())
            .unwrap();
    let soon = rent_soon(&mut w, now);
    assert_eq!(
        soon,
        vec![
            (b.clone(), now - 1_051_300, 0),
            (a.clone(), now - 1_000_000, 51_200)
        ]
    );
    assert_eq!(
        w.boxes[&a].rent_at,
        (now - 1_000_000) as u64 + RENT_PERIOD as u64
    );
    assert!(
        w.boxes.values().all(|x| x.rent_at > 0),
        "every box is marked, near or not"
    );
    assert_eq!(rent_in(now, now), RENT_PERIOD);
    let _ = std::fs::remove_dir_all(&st);
}
