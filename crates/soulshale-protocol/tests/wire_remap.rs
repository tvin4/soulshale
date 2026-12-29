//! Wire codecs carry client registry ids: dynamic block states, items and the block-state /
//! item fields of packets are remapped between the internal registry and the client's registry,
//! including item stacks nested inside data component values (containers, bundles, ...).

use soulshale_base::BlockPos;
use soulshale_data::dynamic;
use soulshale_data::item::ItemId;
use soulshale_protocol::codec::{Decode, Encode, Reader, write_len, write_varint};
use soulshale_protocol::components::ids as component_ids;
use soulshale_protocol::item::{InstalledRegistries, ItemStack, encode_container_contents};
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
    // Enough dynamic items that the client id is within the dynamic item registry size.
    for i in 0..10 {
        dynamic::register_item(&format!("modtest:dummy_{i}")).unwrap_or_else(|e| panic!("{e}"));
    }
    let wire_item = u16::try_from(soulshale_data::item::ITEMS.len() + 2).expect("wire id");
    assert_ne!(wire_item, item.0);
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
    write_varint(&mut client_wire, 1);
    write_varint(&mut client_wire, i32::from(wire_item));
    client_wire.extend_from_slice(&[0, 0]);
    assert_eq!(
        ItemStack::decode_untrusted(&mut Reader::new(&client_wire), &InstalledRegistries)
            .expect("decode"),
        stack
    );

    // Nested stacks inside component values (`container`, nested containers): the client wire
    // carries the client item id at every level and decodes back to the internal ids.
    let stone = ItemId::by_name("minecraft:stone").expect("stone");
    let inner_stack = {
        let mut s = ItemStack::new(stone.0, 1);
        s.set_component(
            component_ids::CONTAINER,
            encode_container_contents(&[stack.clone()]).expect("inner container"),
        );
        s
    };
    let mut shulker = ItemStack::new(stone.0, 1);
    shulker.set_component(
        component_ids::CONTAINER,
        encode_container_contents(&[inner_stack]).expect("outer container"),
    );
    let mut wire = Vec::new();
    shulker.encode(&mut wire);
    let mut r = Reader::new(&wire);
    assert_eq!(r.varint().expect("count"), 1);
    assert_eq!(r.varint().expect("item"), i32::from(stone.0));
    assert_eq!(r.varint().expect("added"), 1);
    assert_eq!(r.varint().expect("removed"), 0);
    assert_eq!(
        r.varint().expect("type"),
        i32::from(component_ids::CONTAINER)
    );
    // Outer container: one slot holding the inner stack.
    assert_eq!(r.varint().expect("slots"), 1);
    assert_eq!(r.varint().expect("inner count"), 1);
    assert_eq!(r.varint().expect("inner item"), i32::from(stone.0));
    assert_eq!(r.varint().expect("added"), 1);
    assert_eq!(r.varint().expect("removed"), 0);
    assert_eq!(
        r.varint().expect("type"),
        i32::from(component_ids::CONTAINER)
    );
    // Inner container: one slot holding the dynamic item, which carries the client id.
    assert_eq!(r.varint().expect("slots"), 1);
    assert_eq!(r.varint().expect("item count"), 1);
    assert_eq!(r.varint().expect("item"), i32::from(wire_item));
    assert_eq!(r.varint().expect("added"), 0);
    assert_eq!(r.varint().expect("removed"), 0);
    assert_eq!(
        ItemStack::decode_plain(&mut Reader::new(&wire)).expect("decode nested"),
        shulker
    );
    assert_eq!(
        ItemStack::decode_untrusted(&mut Reader::new(&wire), &InstalledRegistries)
            .expect("decode nested untrusted"),
        shulker
    );

    // `pot_decorations` lists bare item ids; they are remapped too.
    let mut pot_value = Vec::new();
    write_len(&mut pot_value, 4);
    write_varint(&mut pot_value, i32::from(item.0));
    for _ in 0..3 {
        write_varint(&mut pot_value, 0);
    }
    let mut pot = ItemStack::new(stone.0, 1);
    pot.set_component(component_ids::POT_DECORATIONS, pot_value.into_boxed_slice());
    let mut wire = Vec::new();
    pot.encode(&mut wire);
    let mut r = Reader::new(&wire);
    for _ in 0..5 {
        r.varint().expect("pot header");
    }
    assert_eq!(r.varint().expect("pot list"), 4);
    assert_eq!(r.varint().expect("pot item"), i32::from(wire_item));
    assert_eq!(
        ItemStack::decode_untrusted(&mut Reader::new(&wire), &InstalledRegistries)
            .expect("decode pot"),
        pot
    );
}
