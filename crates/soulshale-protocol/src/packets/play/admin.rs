//! Play packets of the operator screens: abilities, difficulty, game mode switcher, game rule
//! screen, F3+I tag queries and the spectator teleport.

use crate::Packet;
use crate::codec::{Decode, DecodeLimited, Encode, Reader, Result, write_len, write_varint};
use crate::types::{BlockPos, Identifier, Nbt, Uuid};

/// The most entries of `set_game_rule` (`ServerboundSetGameRulePacket`'s `list(256)`).
pub const MAX_GAME_RULE_ENTRIES: usize = 256;

/// The longest value of a `set_game_rule` entry (`stringUtf8(64)`).
pub const MAX_GAME_RULE_VALUE: usize = 64;

/// `player_abilities` (serverbound): the client started or stopped flying.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "player_abilities", bucket = "movement")]
pub struct PlayerAbilitiesServerbound {
    /// Bit 2 is `flying`; the other bits are ignored.
    pub flags: u8,
}

impl PlayerAbilitiesServerbound {
    /// `isFlying`.
    pub fn is_flying(&self) -> bool {
        self.flags & 2 != 0
    }
}

/// `change_difficulty` (serverbound): the difficulty button of the options screen.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "change_difficulty")]
pub struct ChangeDifficultyServerbound {
    /// The raw `Difficulty` id; ids out of range wrap (`OutOfBoundsStrategy.WRAP`).
    #[field(varint)]
    pub difficulty: i32,
}

/// `lock_difficulty`: the lock button of the options screen.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "lock_difficulty")]
pub struct LockDifficulty {
    pub locked: bool,
}

/// `block_entity_tag_query`: F3+I on a block.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "block_entity_tag_query", bucket = "command")]
pub struct BlockEntityTagQuery {
    #[field(varint)]
    pub transaction_id: i32,
    pub pos: BlockPos,
}

/// `entity_tag_query`: F3+I on an entity.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "entity_tag_query", bucket = "command")]
pub struct EntityTagQuery {
    #[field(varint)]
    pub transaction_id: i32,
    #[field(varint)]
    pub entity_id: i32,
}

/// `teleport_to_entity`: the spectator menu's teleport.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "teleport_to_entity", bucket = "movement")]
pub struct TeleportToEntity {
    pub uuid: Uuid,
}

/// `tag_query`: the answer to a tag query; `None` when the block has no block entity.
#[derive(Debug, Clone, PartialEq)]
pub struct TagQuery {
    pub transaction_id: i32,
    pub tag: Nbt,
}

impl Encode for TagQuery {
    fn encode(&self, out: &mut Vec<u8>) {
        write_varint(out, self.transaction_id);
        self.tag.encode(out);
    }
}

impl Decode for TagQuery {
    fn decode(r: &mut Reader<'_>) -> Result<Self> {
        let transaction_id = r.varint()?;
        let tag = Nbt::decode_limited(r, 2_097_152)?;
        Ok(TagQuery {
            transaction_id,
            tag,
        })
    }
}

impl crate::Packet for TagQuery {
    const ID: i32 = crate::ids::play::clientbound::TAG_QUERY;
    const NAME: &'static str = "tag_query";
    const STATE: crate::State = crate::State::Play;
    const DIRECTION: crate::Direction = crate::Direction::Clientbound;
    const COST: u16 = 1;
    const BUCKET: crate::Bucket = crate::Bucket::Default;
}
