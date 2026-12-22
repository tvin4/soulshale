//! The locator bar of a world (`ServerWaypointManager`): `waypoint_transmit_range`,
//! `waypoint_receive_range` and the waypoint packets arrived after 1.21.1, so on 1.21.1 the
//! manager does nothing.

use soulshale_game::entities::Entities;
use soulshale_protocol::tap::PacketTap;

use crate::compute::Compute;
use crate::global::Global;

pub(crate) struct Waypoints {
    /// Ticks between two position updates (`performance.crowd.waypoint-interval`).
    pub(crate) interval: u8,
}

impl Default for Waypoints {
    fn default() -> Self {
        Self { interval: 1 }
    }
}

impl Waypoints {
    pub(crate) fn tick(
        &mut self,
        _entities: &mut Entities,
        _global: &Global,
        _compute: &Compute,
        _tap: &PacketTap,
        _tick: u64,
    ) {
    }
}
