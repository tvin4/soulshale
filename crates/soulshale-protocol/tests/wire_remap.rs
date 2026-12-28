//! Wire codecs carry client registry ids: dynamic block states, items and the block-state /
//! item fields of packets are remapped between the internal registry and the client's registry.

use soulshale_base::BlockPos;
use soulshale_data::dynamic;
use soulshale_protocol::codec::{Decode, Encode, Reader};
use soulshale_protocol::item::{InstalledRegistries, ItemStack};
use soulshale_protocol::packets::play::clientbound::{BlockUpdate, SectionBlocksUpdate};

#[test]
fn packets_remap_dynamic_states_and_items_to_client_ids() {
    let props = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let block = dynamic::register_block_def("modtest:wire_block", &props, &[], None)
        .unwrap_or_else(|e| panic!("{e}"));
    let info = block.info();
    let first = info.first_state;
    let wire_first = 40_000u16;
    for offset in 0..info.state_count {
        dynamic::set_wire_state(first + offset, wire_first + offset);
    }
    let item = dynamic::register_item("modtest:wire_item").unwrap_or_else(|e| panic!("{e}"));
    let wire_item = 30_000u16;
    dynamic::set_wire_item(item.0, wire_item);

    // `block_update`: the state is the client's state id.
    let internal = first + 2;
    let packet = BlockUpdate {
        pos: BlockPos::new(4, 70, -3),
        state: i32::from(internal),
    };
    let mut body = Vec::new();
    packet.encode(&mut body);
    let mut r = Reader::new(&body);
    assert_eq!(BlockPos::decode(&mut r).expect("pos"), packet.pos);
    assert_eq!(r.varint().expect("state"), i32::from(wire_first + 2));
    let decoded = BlockUpdate::decode(&mut Reader::new(&body)).expect("decode");
    assert_eq!(decoded.state, i32::from(internal));

    // `section_blocks_update`: every packed change carries the client's state id.
    let relative = (4i64 << 8) | (7i64 << 4) | 2;
    let packed = (i64::from(internal) << 12) | relative;
    let section = SectionBlocksUpdate {
        section: 1234567,
        changes: vec![packed],
    };
    let mut body = Vec::new();
    section.encode(&mut body);
    let mut r = Reader::new(&body);
    assert_eq!(r.i64().expect("section"), 1234567);
    assert_eq!(r.varint().expect("len"), 1);
    let wire_packed = r.varlong().expect("change");
    assert_eq!(wire_packed, (i64::from(wire_first + 2) << 12) | relative);
    let decoded = SectionBlocksUpdate::decode(&mut Reader::new(&body)).expect("decode");
    assert_eq!(decoded.changes, vec![packed]);

    // Item stacks: the trusted and untrusted codecs both use client item ids on the wire and
    // internal ids in memory.
    let stack = ItemStack::new(item.0, 1);
    let mut wire = Vec::new();
    stack.encode(&mut wire);
    let mut r = Reader::new(&wire);
    assert_eq!(r.varint().expect("count"), 1);
    assert_eq!(r.varint().expect("item"), i32::from(wire_item));
    assert_eq!(
        ItemStack::decode_plain(&mut Reader::new(&wire)).expect("decode"),
        stack
    );

    let mut wire = Vec::new();
    stack.encode_untrusted(&mut wire);
    let mut r = Reader::new(&wire);
    assert_eq!(r.varint().expect("count"), 1);
    assert_eq!(r.varint().expect("item"), i32::from(wire_item));
    assert_eq!(
        ItemStack::decode_untrusted(&mut Reader::new(&wire), &InstalledRegistries).expect("decode"),
        stack
    );
    // Client ids decoded from the untrusted codec map back to the internal item.
    let mut client_wire = Vec::new();
    soulshale_protocol::codec::write_varint(&mut client_wire, 1);
    soulshale_protocol::codec::write_varint(&mut client_wire, i32::from(wire_item));
    client_wire.extend_from_slice(&[0, 0]);
    assert_eq!(
        ItemStack::decode_untrusted(&mut Reader::new(&client_wire), &InstalledRegistries)
            .expect("decode"),
        stack
    );
}
