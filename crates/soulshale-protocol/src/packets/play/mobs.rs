//! Play packets of mobs, combat and vehicles: attacks and interactions of a player, riding.

use crate::codec::{Decode, Encode, Error, Reader, Result, write_varint};
use crate::packets::play::serverbound::Hand;
use crate::types::{VarIntList, Vec3};
use crate::{Bucket, Direction, Packet, State};
use crate::ids as packet_ids;

/// The action of the 1.21.1 `interact` packet.
#[derive(Debug, Clone, PartialEq)]
pub enum InteractAction {
    /// Use a hand on the entity (`INTERACT`).
    Interact,
    /// Attack the entity (`ATTACK`; a left click).
    Attack,
    /// Use a hand at a point relative to the entity (`INTERACT_AT`).
    InteractAt { x: f32, y: f32, z: f32 },
}

/// `interact`: the player uses a hand on an entity at a point relative to the entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Interact {
    pub entity_id: i32,
    pub action: InteractAction,
    /// The hand of `Interact` and `InteractAt`; `None` for `Attack`.
    pub hand: Option<Hand>,
    pub using_secondary_action: bool,
}

impl Encode for Interact {
    fn encode(&self, out: &mut Vec<u8>) {
        write_varint(out, self.entity_id);
        match self.action {
            InteractAction::Interact => write_varint(out, 0),
            InteractAction::Attack => write_varint(out, 1),
            InteractAction::InteractAt { x, y, z } => {
                write_varint(out, 2);
                out.extend_from_slice(&x.to_be_bytes());
                out.extend_from_slice(&y.to_be_bytes());
                out.extend_from_slice(&z.to_be_bytes());
            }
        }
        if let Some(hand) = self.hand {
            write_varint(out, i32::from(hand as u8));
        }
        out.push(u8::from(self.using_secondary_action));
    }
}

impl Decode for Interact {
    fn decode(r: &mut Reader<'_>) -> Result<Self> {
        let entity_id = r.varint()?;
        let action = match r.varint()? {
            0 => InteractAction::Interact,
            1 => InteractAction::Attack,
            2 => InteractAction::InteractAt {
                x: r.f32()?,
                y: r.f32()?,
                z: r.f32()?,
            },
            _ => return Err(Error::Invalid("interact action")),
        };
        let hand = match action {
            InteractAction::Attack => None,
            _ => Some(match r.varint()? {
                0 => Hand::MainHand,
                1 => Hand::OffHand,
                _ => return Err(Error::Invalid("hand")),
            }),
        };
        let using_secondary_action = r.u8()? != 0;
        Ok(Interact {
            entity_id,
            action,
            hand,
            using_secondary_action,
        })
    }
}

impl Packet for Interact {
    const ID: i32 = packet_ids::play::serverbound::INTERACT;
    const NAME: &'static str = "interact";
    const STATE: State = State::Play;
    const DIRECTION: Direction = Direction::Serverbound;
    const COST: u16 = 1;
    const BUCKET: Bucket = Bucket::Interact;
}

impl crate::value::PacketFields for Interact {
    fn to_value(
        &self,
        names: crate::value::Names<'_>,
    ) -> crate::value::Compound {
        let mut c = crate::value::Compound::new();
        crate::value::put(&mut c, "entity_id", &self.entity_id, names);
        let action = match self.action {
            InteractAction::Interact => 0,
            InteractAction::Attack => 1,
            InteractAction::InteractAt { .. } => 2,
        };
        crate::value::put(&mut c, "action", &action, names);
        if let InteractAction::InteractAt { x, y, z } = self.action {
            crate::value::put(&mut c, "x", &x, names);
            crate::value::put(&mut c, "y", &y, names);
            crate::value::put(&mut c, "z", &z, names);
        }
        let hand = self.hand.map(|h| i32::from(h as u8));
        crate::value::put(&mut c, "hand", &hand, names);
        crate::value::put(
            &mut c,
            "using_secondary_action",
            &self.using_secondary_action,
            names,
        );
        c
    }

    fn from_value(
        c: &crate::value::Compound,
        names: crate::value::Names<'_>,
    ) -> Result<Self> {
        let entity_id: i32 = crate::value::get(c, "entity_id", "entity_id", names)?;
        let action: i32 = crate::value::get(c, "action", "action", names)?;
        let action = match action {
            0 => InteractAction::Interact,
            1 => InteractAction::Attack,
            2 => InteractAction::InteractAt {
                x: crate::value::get(c, "x", "x", names)?,
                y: crate::value::get(c, "y", "y", names)?,
                z: crate::value::get(c, "z", "z", names)?,
            },
            _ => return Err(Error::Invalid("interact action")),
        };
        let hand: Option<i32> = crate::value::get(c, "hand", "hand", names)?;
        let hand = match hand {
            Some(0) => Some(Hand::MainHand),
            Some(1) => Some(Hand::OffHand),
            Some(_) => return Err(Error::Invalid("hand")),
            None => None,
        };
        let using_secondary_action: bool =
            crate::value::get(c, "using_secondary_action", "using_secondary_action", names)?;
        Ok(Interact {
            entity_id,
            action,
            hand,
            using_secondary_action,
        })
    }

    fn wire_fields() -> Vec<&'static str> {
        Vec::new()
    }
}

/// `move_vehicle` (serverbound): where the client moved the vehicle it controls.
#[derive(Debug, Clone, PartialEq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "move_vehicle", bucket = "movement")]
pub struct MoveVehicle {
    #[field(finite)]
    pub x: f64,
    #[field(finite)]
    pub y: f64,
    #[field(finite)]
    pub z: f64,
    #[field(finite)]
    pub y_rot: f32,
    #[field(finite)]
    pub x_rot: f32,
}

/// `paddle_boat`: which paddles of its boat the client turns.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Serverbound, name = "paddle_boat", bucket = "movement")]
pub struct PaddleBoat {
    pub left: bool,
    pub right: bool,
}

/// `set_passengers`: the passengers of a vehicle.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Clientbound, name = "set_passengers")]
pub struct SetPassengers {
    #[field(varint)]
    pub vehicle: i32,
    #[field(max_len = 1 << 16)]
    pub passengers: VarIntList,
}

/// `set_entity_link`: a leashed entity and its holder (`0` = none).
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Clientbound, name = "set_entity_link")]
pub struct SetEntityLink {
    pub source_id: i32,
    pub dest_id: i32,
}

/// `move_vehicle` (clientbound): the server's position of the vehicle the client controls.
#[derive(Debug, Clone, PartialEq, Packet)]
#[packet(state = Play, dir = Clientbound, name = "move_vehicle")]
pub struct MoveVehicleBack {
    pub position: Vec3,
    pub y_rot: f32,
    pub x_rot: f32,
}

/// `animate`: an entity animation (0 = wake up, players only: the client casts the entity to
/// a player; 1 = critical hit, 2 = magic critical hit). Hand swings are `swing_animation`.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Clientbound, name = "animate")]
pub struct Animate {
    #[field(varint)]
    pub entity_id: i32,
    pub action: u8,
}

/// `cooldown` (1.21.1): an item the client may not use for `duration` ticks.
#[derive(Debug, Clone, PartialEq, Eq, Packet)]
#[packet(state = Play, dir = Clientbound, name = "cooldown")]
pub struct Cooldown {
    #[field(varint, registry = soulshale_data::names::registry::ITEM)]
    pub item: i32,
    #[field(varint)]
    pub duration: i32,
}
