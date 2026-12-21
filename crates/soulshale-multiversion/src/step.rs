//! The step code shared by every step below the newest one (1.20 … 26.1 ↔ their successor);
//! the formats before 1.20.5 that need more than a few lines are in [`crate::legacy`].
//!
//! Ids come from the step's generated [`Tables`]. The wire formats are this module's knowledge:
//! each packet whose format changed somewhere between 1.20 and 26.2 is read in the format of
//! the step's newer version and written in the format of its older version (the `V*` protocol
//! numbers mark where a format changed). Packets that only carry registry ids get them
//! rewritten; everything else only gets its packet id rewritten. Packets whose Java shape
//! changed in the step ([`Tables::changed`]) and that are not handled here are dropped rather
//! than sent in a form the client cannot read.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "wire format conversion: values are clamped to the target type's range first"
)]

use std::sync::{Arc, Mutex, PoisonError};

use crate::chain::{ClientboundStep, Ctx, ServerboundStep};
use crate::chunk::{self, Kind};
use crate::common::{self, Registries};
use crate::generated::{Cb, Sb};
use crate::io;
use crate::legacy::{self, V1_20_2, V1_20_3, V1_20_5};
use crate::portable::Items;
use crate::table::{PacketTable, Tables};
use crate::{Result, State};
use soulshale_protocol::Error;
use soulshale_protocol::codec::{Reader, write_varint};

mod entity;
mod older;
mod play;

/// 1.21 (enchantments, paintings and chat types synchronised; attribute modifiers by id).
pub(crate) const V1_21: i32 = 767;
/// 1.21.2 (container ids as VarInt, new player positions and input, recipe book, sea level).
pub(crate) const V1_21_2: i32 = 768;
/// 1.21.4 (particles always shown, held slot as VarInt, player loaded, model data lists).
pub(crate) const V1_21_4: i32 = 769;
/// 1.21.5 (hashed stacks, heightmap lists, palettes without length, team enums, chat index).
pub(crate) const V1_21_5: i32 = 770;
/// 1.21.6 (difficulty as VarInt, shift through player input only).
pub(crate) const V1_21_6: i32 = 771;
/// 1.21.9 (velocities as `LpVec3`, respawn data, explosion particles).
pub(crate) const V1_21_9: i32 = 773;
/// 26.1 (fluid counts in sections, world clocks, attack packet, item templates).
pub(crate) const V26_1: i32 = 775;
/// 26.2 (online mode, session id, team colours).
pub(crate) const V26_2: i32 = 776;

/// Longest JSON text component a client before 1.20.3 reads (`Component.Serializer`).
const JSON_TEXT_MAX: usize = 262_144;

/// Teleport id of the teleports a step makes up for rotations (`player_rotation` before 1.21.2,
/// relative ones before 1.21.9). Vanilla counts its ids up from 0, so this one is never the
/// server's; the client's acceptance of it is not passed on.
const SYNTHETIC_TELEPORT: i32 = -0x564c;

/// The newest version's id of entry `id` of static registry `registry` in the numbering of the
/// version of protocol `protocol`.
pub(crate) fn to_newest(registry: &str, protocol: i32, id: i32) -> Option<u16> {
    let mut id = id;
    for t in crate::STEPS.iter().filter(|t| t.protocol >= protocol) {
        id = t.newer(registry, id)?;
    }
    u16::try_from(id).ok()
}

/// Opens both halves of a step for one connection.
pub(crate) fn open(t: &'static Tables) -> (Box<dyn ClientboundStep>, Box<dyn ServerboundStep>) {
    let shared = Arc::new(Mutex::new(Registries::default()));
    (
        Box::new(Clientbound {
            t,
            regs: Arc::clone(&shared),
            legacy: legacy::State1::default(),
            clock: None,
        }),
        Box::new(Serverbound {
            t,
            regs: shared,
            rot: [0.0; 2],
        }),
    )
}

fn packets(t: &Tables, state: State, clientbound: bool) -> Option<&'static PacketTable> {
    let i: usize = match state {
        State::Login => 0,
        State::Configuration => 2,
        State::Play => 4,
        State::Handshake | State::Status => return None,
    };
    t.packets
        .get(i.saturating_add(usize::from(!clientbound)))
        .copied()
}

fn changed(t: &Tables, state: State, clientbound: bool) -> &'static [i32] {
    let i: usize = match state {
        State::Login => 0,
        State::Configuration => 2,
        State::Play => 4,
        State::Handshake | State::Status => return &[],
    };
    t.changed
        .get(i.saturating_add(usize::from(!clientbound)))
        .copied()
        .unwrap_or(&[])
}

/// Block state sizes of both versions.
fn block_kind(t: &Tables) -> Kind {
    Kind {
        entries: 4096,
        max_indirect: 8,
        global_new: chunk::global_bits(t.block_state.to_old.len()),
        global_old: chunk::global_bits(t.block_state.to_new.len()),
    }
}

#[derive(Debug)]
struct Clientbound {
    t: &'static Tables,
    /// Shared with the serverbound half (creative items name synchronised entries).
    regs: Arc<Mutex<Registries>>,
    /// What the steps below 1.20.5 keep.
    legacy: legacy::State1,
    /// The day clock of the last `set_time` that had one (steps from 26.1 to older).
    clock: Option<DayClock>,
}

/// The overworld's day time as of a game time (`set_time` with world clocks, 26.1 and later).
#[derive(Debug, Clone, Copy)]
struct DayClock {
    game: i64,
    day: i64,
    ticking: bool,
}

impl ClientboundStep for Clientbound {
    fn translate(
        &mut self,
        state: State,
        body: &[u8],
        out: &mut Vec<u8>,
        ctx: &Ctx<'_>,
    ) -> Result<bool> {
        let t = self.t;
        let Some(table) = packets(t, state, true) else {
            out.extend_from_slice(body);
            return Ok(true);
        };
        let mut r = Reader::new(body);
        let id = r.varint()?;
        let mut regs = self.regs.lock().unwrap_or_else(PoisonError::into_inner);
        let mut c = Cx {
            t,
            regs: &mut regs,
            ctx,
            state,
            legacy: &mut self.legacy,
            clock: &mut self.clock,
        };
        if state == State::Login {
            let Some(old) = table.older(id) else {
                return Ok(false);
            };
            write_varint(out, old);
            return c.login(id, &mut r, out);
        }
        let kind = t
            .clientbound(state, id)
            .ok_or(Error::Invalid("packet id"))?;
        if state == State::Configuration {
            // A client before 1.20.2 has no configuration phase.
            if c.at(V1_20_2) {
                return legacy::configuration_1_20_1(t, c.legacy, c.regs, kind, &mut r, out, ctx);
            }
            if c.at(V1_20_5) {
                if let Some(keep) = legacy::configuration_1_20_4(t, c.legacy, kind, &mut r, ctx)? {
                    return Ok(keep);
                }
                // The registries collected so far go first, in one codec.
                if let Some(codec) = legacy::registry_codec(t, c.legacy, c.regs)? {
                    let mut packet = Vec::new();
                    let keep = c.translate(table, id, kind, &mut r, &mut packet)?;
                    out.extend_from_slice(&codec);
                    if keep {
                        ctx.emit(packet);
                    }
                    return Ok(true);
                }
            }
        }
        c.translate(table, id, kind, &mut r, out)
    }

    fn stateless(&self, state: State, id: i32) -> bool {
        // Only packets that change the connection's registries depend on more than the body.
        state == State::Play
            && !matches!(
                self.t.clientbound(state, id),
                Some(
                    Cb::Login
                        | Cb::Respawn
                        | Cb::UpdateTags
                        | Cb::StartConfiguration
                        | Cb::UpdateRecipes
                        | Cb::PlaceGhostRecipe
                        | Cb::ServerData
                        | Cb::ChunkBatchStart
                        | Cb::ChunkBatchFinished
                        | Cb::ResourcePackPush
                ) | None
            )
    }

    fn entity_type_older(&self, new: i32) -> Option<i32> {
        self.t.older("minecraft:entity_type", new)
    }
}

/// One clientbound translation.
struct Cx<'a, 'c> {
    t: &'static Tables,
    regs: &'a mut Registries,
    ctx: &'a Ctx<'c>,
    state: State,
    legacy: &'a mut legacy::State1,
    clock: &'a mut Option<DayClock>,
}

impl Cx<'_, '_> {
    /// Translates a configuration or play packet `kind` (newer id `id`) after its id.
    fn translate(
        &mut self,
        table: &PacketTable,
        id: i32,
        kind: Cb,
        r: &mut Reader<'_>,
        out: &mut Vec<u8>,
    ) -> Result<bool> {
        // Packets the older version only has in another form.
        if let Some(done) = self.legacy_converted(kind, r, out)? {
            return Ok(done);
        }
        if self.state == State::Play
            && let Some(done) = self.converted(kind, r, out)?
        {
            return Ok(done);
        }
        let Some(old) = table.older(id) else {
            return Ok(false);
        };
        write_varint(out, old);
        let handled = match self.state {
            State::Configuration => self.configuration(kind, r, out)?,
            _ => self.play(kind, r, out)?,
        };
        match handled {
            Some(keep) => Ok(keep),
            None if changed(self.t, self.state, true).contains(&id) => Ok(false),
            None => {
                out.extend_from_slice(r.take_rest());
                Ok(true)
            }
        }
    }

    /// Whether text components are JSON in the older version (before 1.20.3) but not in the
    /// newer one.
    fn json(&self) -> bool {
        self.at(V1_20_3)
    }

    /// Packets of versions before 1.20.5 that the older one has in another form or not at all.
    fn legacy_converted(
        &mut self,
        kind: Cb,
        r: &mut Reader<'_>,
        out: &mut Vec<u8>,
    ) -> Result<Option<bool>> {
        if self.t.next_protocol > V1_20_3 {
            return Ok(None);
        }
        match kind {
            Cb::ResourcePackPush if self.at(V1_20_3) => {
                write_varint(out, self.old_id(Cb::ResourcePack)?);
                legacy::resource_pack_1_20_2(&mut self.regs.legacy, r, out)?;
            }
            Cb::ResourcePackPop if self.at(V1_20_3) => return Ok(Some(false)),
            Cb::ResetScore if self.at(V1_20_3) => {
                write_varint(out, self.old_id(Cb::SetScore)?);
                legacy::reset_score_1_20_2(r, out)?;
            }
            Cb::StartConfiguration if self.at(V1_20_2) => {
                legacy::configuration_acknowledged(self.t, self.ctx)?;
                return Ok(Some(false));
            }
            Cb::ChunkBatchStart if self.at(V1_20_2) => return Ok(Some(false)),
            Cb::ChunkBatchFinished if self.at(V1_20_2) => {
                legacy::chunk_batch_received(self.t, self.ctx)?;
                return Ok(Some(false));
            }
            Cb::AddEntity if self.at(V1_20_2) => {
                // Players had their own packet before 1.20.2.
                let mut peek = r.clone();
                peek.varint()?;
                peek.skip(16)?;
                let kind = peek.varint()?;
                let player = usize::try_from(kind)
                    .ok()
                    .and_then(|k| self.t.new_entity_types.get(k))
                    == Some(&"minecraft:player");
                if !player {
                    return Ok(None);
                }
                write_varint(out, self.old_id(Cb::AddPlayer)?);
                io::varint(r, out)?;
                io::bytes(r, out, 16)?;
                r.varint()?;
                io::bytes(r, out, 24)?;
                let pitch = r.u8()?;
                let yaw = r.u8()?;
                out.push(yaw);
                out.push(pitch);
            }
            _ => return Ok(None),
        }
        Ok(Some(true))
    }

    fn next(&self) -> i32 {
        self.t.next_protocol
    }

    fn old(&self) -> i32 {
        self.t.protocol
    }

    /// Whether the format changed at `v` in this step.
    fn at(&self, v: i32) -> bool {
        self.t.next_protocol >= v && self.t.protocol < v
    }

    fn items(&self) -> Items<'_> {
        Items {
            t: self.t,
            regs: self.regs,
            clientbound: true,
            depth: 0,
        }
    }

    fn old_id(&self, kind: Cb) -> Result<i32> {
        self.t
            .old_clientbound(self.state, kind)
            .ok_or(Error::Invalid("packet the older version lacks"))
    }

    fn block_state(&self, id: i32) -> i32 {
        self.t.block_state.older(id).unwrap_or(0)
    }

    fn login(&mut self, id: i32, r: &mut Reader<'_>, out: &mut Vec<u8>) -> Result<bool> {
        // 2: `login_finished` (`game_profile` before 1.21.2): profile, then a strict error
        // handling flag (1.20.5–1.21.1) and the session id (26.2).
        if id == 2 {
            io::bytes(r, out, 16)?;
            io::string(r, out)?;
            let n = io::len(r, 16, 2)?;
            io::write_len(out, n);
            for _ in 0..n {
                io::string(r, out)?;
                io::string(r, out)?;
                if io::boolean(r, out)? {
                    io::string(r, out)?;
                }
            }
            // The strict error handling flag (1.20.5–1.21.1).
            if self.next() < V1_21_2 && self.next() >= V1_20_5 {
                let flag = r.take(1)?;
                if self.old() >= V1_20_5 {
                    out.extend_from_slice(flag);
                }
            } else if self.old() < V1_21_2 && self.old() >= V1_20_5 {
                out.push(0);
            }
            out.extend_from_slice(r.take_rest());
            // A client before 1.20.2 is in play now: the step acknowledges the login for it.
            if self.at(V1_20_2) {
                legacy::login_acknowledged(self.ctx);
            }
            return Ok(true);
        }
        // 1: `hello` (encryption request); 1.20.5 added whether to authenticate.
        if id == 1 && self.at(V1_20_5) {
            let rest = r.take_rest();
            out.extend_from_slice(rest.get(..rest.len().saturating_sub(1)).unwrap_or_default());
            return Ok(true);
        }
        out.extend_from_slice(r.take_rest());
        Ok(true)
    }

    fn configuration(
        &mut self,
        kind: Cb,
        r: &mut Reader<'_>,
        out: &mut Vec<u8>,
    ) -> Result<Option<bool>> {
        match kind {
            Cb::SelectKnownPacks => {
                common::known_packs(r, out, self.t.next_protocol, self.t.protocol)?;
            }
            Cb::RegistryData if self.old() >= V1_20_5 => {
                return self.regs.registry_data(self.t, r, out).map(Some);
            }
            Cb::UpdateTags => self.regs.update_tags(self.t, r, out)?,
            Cb::Disconnect if self.json() => legacy::component(r, out, true)?,
            _ => return Ok(None),
        }
        Ok(Some(true))
    }

    /// Packets of the newer version that the older one receives as another packet. `None`:
    /// not one of them.
    fn converted(
        &mut self,
        kind: Cb,
        r: &mut Reader<'_>,
        out: &mut Vec<u8>,
    ) -> Result<Option<bool>> {
        match kind {
            Cb::Cooldown => {
                write_varint(out, self.old_id(Cb::Cooldown)?);
                let item = r.varint()?;
                let Some(item) = self.t.older("minecraft:item", item) else {
                    return Ok(Some(false));
                };
                write_varint(out, item);
                io::varint(r, out)?;
            }
            _ => return Ok(None),
        }
        Ok(Some(true))
    }
}

/// One network NBT text component as a JSON string (before 1.20.3).
fn json_slice(nbt: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    legacy::component(&mut Reader::new(nbt), &mut out, true)?;
    Ok(out)
}

/// The bytes of one network NBT tag.
fn nbt_slice<'a>(r: &mut Reader<'a>) -> Result<&'a [u8]> {
    let start = r.rest();
    let mut sink = Vec::new();
    io::nbt(r, &mut sink)?;
    start
        .get(..start.len().saturating_sub(r.remaining()))
        .ok_or(Error::UnexpectedEnd)
}

/// Skips a `ResolvableProfile` (1.21.9): a full profile or a partial one, then a skin patch.
fn skip_profile(r: &mut Reader<'_>) -> Result<()> {
    let mut sink = Vec::new();
    let full = r.u8()? != 0;
    if full {
        r.skip(16)?;
        r.string(io::MAX_STRING)?;
    } else {
        if r.u8()? != 0 {
            r.string(io::MAX_STRING)?;
        }
        if r.u8()? != 0 {
            r.skip(16)?;
        }
    }
    let p = io::len(r, 16, 2)?;
    for _ in 0..p {
        io::string(r, &mut sink)?;
        io::string(r, &mut sink)?;
        if r.u8()? != 0 {
            r.string(io::MAX_STRING)?;
        }
    }
    // Skin patch: optional body, cape, elytra (identifiers), optional model.
    for _ in 0..3 {
        if r.u8()? != 0 {
            r.string(io::MAX_STRING)?;
        }
    }
    if r.u8()? != 0 {
        r.varint()?;
    }
    Ok(())
}

/// Degrees as a byte angle.
fn angle(deg: f32) -> u8 {
    let v = (deg * 256.0 / 360.0).rem_euclid(256.0).floor();
    #[allow(clippy::as_conversions, reason = "0..256 after rem_euclid")]
    let v = v as u32;
    u8::try_from(v & 0xff).unwrap_or(0)
}

/// The UUID older clients identify an attribute modifier by (1.21 named them): the one the
/// client itself uses for sprinting, else one derived from the name.
fn modifier_uuid(id: &str) -> [u8; 16] {
    if id == "minecraft:sprinting" {
        return 0x662a_6b8d_da3e_4c1c_8813_96ea_6097_278d_u128.to_be_bytes();
    }
    // FNV-1a, 128 bit: stable and different per name.
    let mut h: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for b in id.bytes() {
        h ^= u128::from(b);
        h = h.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    h.to_be_bytes()
}

#[derive(Debug)]
struct Serverbound {
    t: &'static Tables,
    regs: Arc<Mutex<Registries>>,
    /// The client's last rotation (for `use_item`, which carries it from 1.21 on).
    rot: [f32; 2],
}

impl ServerboundStep for Serverbound {
    fn translate(
        &mut self,
        state: State,
        body: &[u8],
        out: &mut Vec<u8>,
        _extra: &mut Vec<Vec<u8>>,
    ) -> Result<bool> {
        let t = self.t;
        let Some(table) = packets(t, state, false) else {
            out.extend_from_slice(body);
            return Ok(true);
        };
        let mut r = Reader::new(body);
        let id = r.varint()?;
        if state == State::Login {
            write_varint(
                out,
                table
                    .newer(id)
                    .ok_or(Error::Invalid("packet unknown to the server's version"))?,
            );
            // 0: `hello`, whose profile id was optional before 1.20.2.
            if id == 0 && self.at(V1_20_2) {
                legacy::hello_1_20_1(&mut r, out)?;
                return Ok(true);
            }
            out.extend_from_slice(r.take_rest());
            return Ok(true);
        }
        // A client before 1.20.2 is in play while the server configures: it sends nothing.
        if state == State::Configuration && self.at(V1_20_2) {
            return Ok(false);
        }
        let kind = t
            .serverbound(state, id)
            .ok_or(Error::Invalid("packet id"))?;
        if state == State::Play
            && let Some(keep) = self.converted(kind, &mut r, out)?
        {
            return Ok(keep);
        }
        let Some(new_id) = table.newer(id) else {
            // A packet the newer version does not have.
            return Ok(false);
        };
        write_varint(out, new_id);
        let handled = self.packet(state, kind, &mut r, out)?;
        match handled {
            Some(keep) => Ok(keep),
            None if changed(t, state, false).contains(&id) => Ok(false),
            None => {
                out.extend_from_slice(r.take_rest());
                Ok(true)
            }
        }
    }
}

impl Serverbound {
    fn old(&self) -> i32 {
        self.t.protocol
    }

    fn at(&self, v: i32) -> bool {
        self.t.next_protocol >= v && self.t.protocol < v
    }

    /// Packets the newer version receives as another packet.
    fn converted(
        &mut self,
        kind: Sb,
        r: &mut Reader<'_>,
        out: &mut Vec<u8>,
    ) -> Result<Option<bool>> {
        if kind == Sb::ChatCommand && self.at(V1_20_5) {
            legacy::chat_command_1_20_4(self.t, r, out)?;
            return Ok(Some(true));
        }
        Ok(None)
    }

    #[allow(clippy::too_many_lines, reason = "one arm per rewritten packet")]
    fn packet(
        &mut self,
        state: State,
        kind: Sb,
        r: &mut Reader<'_>,
        out: &mut Vec<u8>,
    ) -> Result<Option<bool>> {
        let t = self.t;
        match kind {
            Sb::SelectKnownPacks => common::known_packs(r, out, t.protocol, t.next_protocol)?,
            Sb::ResourcePack if self.at(V1_20_3) => {
                // The pack's id (1.20.3).
                let regs = self.regs.lock().unwrap_or_else(PoisonError::into_inner);
                out.extend_from_slice(&regs.legacy.pack);
                out.extend_from_slice(r.take_rest());
            }
            _ if state != State::Play => return Ok(None),
            Sb::MovePlayerPos
            | Sb::MovePlayerPosRot
            | Sb::MovePlayerRot
            | Sb::MovePlayerStatusOnly => {
                let rest = r.take_rest();
                let rot_at = match kind {
                    Sb::MovePlayerPosRot => Some(24),
                    Sb::MovePlayerRot => Some(0),
                    _ => None,
                };
                if let Some(at) = rot_at {
                    let mut rr = Reader::new(rest.get(at..).unwrap_or_default());
                    self.rot = [rr.f32()?, rr.f32()?];
                }
                out.extend_from_slice(rest);
            }
            Sb::UseItem if self.at(V1_21) => {
                out.extend_from_slice(r.take_rest());
                for v in self.rot {
                    out.extend_from_slice(&v.to_be_bytes());
                }
            }
            Sb::ContainerClick => self.container_click(r, out)?,
            Sb::SetCreativeModeSlot => {
                io::bytes(r, out, 2)?;
                let regs = self.regs.lock().unwrap_or_else(PoisonError::into_inner);
                let items = Items {
                    t,
                    regs: &regs,
                    clientbound: false,
                    depth: 0,
                };
                if items.client_stack(r, out).is_err() {
                    return Ok(Some(false));
                }
            }
            Sb::SetJigsawBlock if self.at(V1_20_3) => {
                // Selection and placement priority (1.20.3).
                out.extend_from_slice(r.take_rest());
                out.extend_from_slice(&[0, 0]);
            }
            Sb::SetBeacon => {
                for _ in 0..2 {
                    if io::boolean(r, out)? {
                        let effect = r.varint()?;
                        write_varint(
                            out,
                            t.newer("minecraft:mob_effect", effect)
                                .ok_or(Error::Invalid("mob effect"))?,
                        );
                    }
                }
            }
            Sb::PlayerAction
            | Sb::ClientCommand
            | Sb::SetJigsawBlock
            | Sb::SetStructureBlock
            | Sb::CookieResponse
            | Sb::SeenAdvancements => {
                out.extend_from_slice(r.take_rest());
            }
            _ => return Ok(None),
        }
        Ok(Some(true))
    }

    /// `container_click`: container id (a byte before 1.21.2), state, slot, button, click type,
    /// changed slots and carried item (full stacks before 1.21.5).
    fn container_click(&mut self, r: &mut Reader<'_>, out: &mut Vec<u8>) -> Result<()> {
        io::bytes(r, out, 1)?;
        io::varint(r, out)?;
        io::bytes(r, out, 3)?;
        io::varint(r, out)?;
        let regs = self.regs.lock().unwrap_or_else(PoisonError::into_inner);
        let items = Items {
            t: self.t,
            regs: &regs,
            clientbound: false,
            depth: 0,
        };
        let n = io::len(r, 128, 3)?;
        io::write_len(out, n);
        for _ in 0..n {
            io::bytes(r, out, 2)?;
            items.click_stack(r, out)?;
        }
        items.click_stack(r, out)?;
        Ok(())
    }
}
