//! Two shapes of bytes from outside that the signing library must refuse and not walk. The reference node refuses both
//! since sigmastate 6.0.7; the library the wallet is built on is taken from a revision that does too (finding 78). If
//! the library is moved and one of these fails or ends the test program, the revision it was moved to has lost a rule.

use ergotree_ir::mir::constant::Constant;
use ergotree_ir::serialization::SigmaSerializable;

/// What the fuzz target `signed_bytes` found on 2026-12-14, less the first byte, which only picked the decoder:
/// 3,400 bytes that read as the start of a transaction and then as one type inside another, thousands deep. The
/// reader called itself once for each, and a stack that runs out ends the process (and with it the app).
const FOUND: &[u8] = include_bytes!("../../../vectors/transaction-types-nested-deep.bin");

#[test]
fn a_transaction_whose_types_nest_thousands_deep_is_refused_on_a_small_stack() {
    // 256 KB: a thirty-second of what a command is given, and less than any thread the wallet starts
    let refused = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| ergo_lib::chain::transaction::Transaction::sigma_parse_bytes(FOUND).map(|_| ()))
        .unwrap()
        .join()
        .expect("the reader did not panic");
    assert_eq!(FOUND.len(), 3400);
    // by the end of the error's name and its depth: the fork calls it TypeDepthExceeded and the reference
    // DeserializeCallDepthExceeded. A library that refuses it under some other name fails here too: read what it said.
    let said = format!("{refused:?}");
    assert!(
        said.contains("DepthExceeded(9)"),
        "refused for its depth, at the ninth type inside the first: {said}"
    );
}

#[test]
fn a_collection_whose_elements_take_no_bytes_is_refused() {
    // a constant of type Coll[Unit] that says it holds 65,535 elements: pull request 1035's own case. Here, that it
    // is refused, and for that, in the words the pull request gives it.
    let bytes = [0x0c, 0x62, 0xff, 0xff, 0x03];
    let said = format!("{:?}", Constant::sigma_parse_bytes(&bytes).map(|_| ()));
    assert!(
        said.starts_with("Err") && said.contains("zero-width"),
        "{said}"
    );
    // one of Coll[Coll[Int]] with one empty inner collection is still read
    assert!(Constant::sigma_parse_bytes(&[0x0c, 0x0c, 0x04, 0x01, 0x00]).is_ok());
}
