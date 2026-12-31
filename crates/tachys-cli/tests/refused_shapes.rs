//! Two shapes of bytes from outside that the signing library must refuse and not walk. The reference node refuses both
//! since sigmastate 6.0.7; the library the wallet is built on is taken from a revision that does too (finding 78). If
//! the library is moved and one of these fails or ends the test program, the revision it was moved to has lost a rule.
//! And a third shape that the library does bound, at a depth that takes more stack than the other shapes tried here: the
//! stack the wallet gives the threads that read a peer's bytes must hold it (finding 80).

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

/// A box whose script, or whose register, holds a box as a constant, and that box another, `depth` times.
fn boxes_in_boxes(depth: usize, in_script: bool) -> Vec<u8> {
    use ergotree_ir::chain::ergo_box::box_value::BoxValue;
    use ergotree_ir::chain::ergo_box::{ErgoBox, NonMandatoryRegisterId, NonMandatoryRegisters};
    use ergotree_ir::chain::tx_id::TxId;
    use ergotree_ir::ergo_tree::ErgoTree;
    // a script of one constant, `true`, that is its whole proposition
    let plain = ErgoTree::sigma_parse_bytes(&[0x10, 0x01, 0x01, 0x01, 0xd1, 0x73, 0x00]).unwrap();
    let made = |script: ErgoTree, registers: NonMandatoryRegisters| {
        ErgoBox::new(
            BoxValue::try_from(1_000_000u64).unwrap(),
            script,
            None,
            registers,
            1,
            TxId::zero(),
            0,
        )
        .unwrap()
    };
    let mut held = made(plain.clone(), NonMandatoryRegisters::empty());
    for _ in 0..depth {
        let constant = Constant::from(held);
        held = if in_script {
            // the same script with a second constant, the box, which nothing in it reads
            let mut bytes = vec![0x10, 0x02, 0x01, 0x01];
            bytes.extend(constant.sigma_serialize_bytes().unwrap());
            bytes.extend([0xd1, 0x73, 0x00]);
            made(
                ErgoTree::sigma_parse_bytes(&bytes).unwrap(),
                NonMandatoryRegisters::empty(),
            )
        } else {
            made(
                plain.clone(),
                NonMandatoryRegisters::new(std::collections::HashMap::from([(
                    NonMandatoryRegisterId::R4,
                    constant,
                )]))
                .unwrap(),
            )
        };
    }
    held.sigma_serialize_bytes().unwrap()
}

/// The library counts how deep it is in what it reads and stops at 110, and a box inside a box is the costliest step
/// found: read to that depth in a release build on x86_64 it took between a half and one megabyte of stack through
/// a script's constants and between a quarter and a half through registers, and in a debug build between two and four
/// either way (measured 2026-12-31). A runtime's worker has 2 MB unless it is given more, and it is on a worker that
/// `serve --accept-parcels` reads what a peer sends: so the wallet gives its workers `tachys::WORKER_STACK`, and here
/// the shape is read on a thread of that size, in whatever build the tests are.
#[test]
fn boxes_nested_in_boxes_are_refused_at_the_librarys_depth_on_a_workers_stack() {
    use ergotree_ir::chain::ergo_box::ErgoBox;
    for in_script in [false, true] {
        // made on a large stack, so that it is the reading that is tried
        let on_a_large_stack = |depth: usize| {
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn(move || boxes_in_boxes(depth, in_script))
                .unwrap()
                .join()
                .unwrap()
        };
        let read = |bytes: Vec<u8>| {
            std::thread::Builder::new()
                .stack_size(tachys::WORKER_STACK)
                .spawn(move || format!("{:?}", ErgoBox::sigma_parse_bytes(&bytes).map(|_| ())))
                .unwrap()
                .join()
                .expect("the reader did not panic")
        };
        // two hundred deep: past the library's depth however it counts a step
        let said = read(on_a_large_stack(200));
        assert!(
            said.contains("DepthExceeded"),
            "in a script: {in_script}; refused for its depth: {said}"
        );
        // and twenty deep is a box like any other
        assert_eq!(
            read(on_a_large_stack(20)),
            "Ok(())",
            "in a script: {in_script}"
        );
    }
}
