// SPDX-License-Identifier: MIT OR Apache-2.0

#![cfg(all(feature = "tl-api", feature = "impl-from-type"))]

use sgram_tl_types::{
    Deserializable, LAYER, Serializable, enums::wallet::StakingPrepared, name_for_id,
    types::WalletStakingPrepared,
};

#[test]
fn layer_237_preserves_schema_ids_and_namespaced_responses() {
    assert_eq!(LAYER, 237);
    let mut declarations = 0;
    for line in include_str!("../tl/api.tl").lines() {
        let Some((name, id_and_params)) = line.split_once('#') else {
            continue;
        };
        let id = id_and_params.split_whitespace().next().unwrap();
        assert_eq!(name_for_id(u32::from_str_radix(id, 16).unwrap()), name);
        declarations += 1;
    }
    assert_eq!(declarations, 1793 + 913);

    // The constructor is unqualified, but its result type lives in the wallet namespace.
    let response: StakingPrepared = WalletStakingPrepared {
        destination: "q".into(),
        value: 7,
        body: vec![1, 2],
    }
    .into();
    let expected = [
        0xaf, 0x3f, 0xa2, 0x3e, // constructor ID
        1, b'q', 0, 0, // destination
        7, 0, 0, 0, 0, 0, 0, 0, // value
        2, 1, 2, 0, // body
    ];
    assert_eq!(response.to_bytes(), expected);
    assert!(StakingPrepared::from_bytes(&expected).unwrap() == response);
}
