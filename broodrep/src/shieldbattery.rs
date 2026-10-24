use std::{
    ffi::{CStr, FromBytesUntilNulError},
    io::Read as _,
};

use byteorder::{BigEndian as BE, LittleEndian as LE, ReadBytesExt as _};
use thiserror::Error;

use crate::{Player, Race};

/// Number of bytes currently understood by [`parse_shieldbattery_section`]. Later section format
/// versions may append fields; callers that only need the typed data can safely read this prefix.
pub(crate) const PARSED_PREFIX_SIZE: usize = 0x5d;

#[derive(Error, Debug)]
pub enum ShieldBatteryDataError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error("invalid string: {0}")]
    InvalidString(#[from] FromBytesUntilNulError),
}

#[derive(Debug, Clone)]
pub struct ShieldBatteryData {
    /// The build number of the StarCraft executable used to play the game.
    pub starcraft_exe_build: u32,
    /// The version string of the ShieldBattery client used to play the game.
    pub shieldbattery_version: String,
    /// Which players were the "main" players in a team game (e.g. Team Melee).
    pub team_game_main_players: [u8; 4],
    /// The starting race for each player in the game.
    pub starting_races: [Race; 12],
    /// The game's ID on ShieldBattery (a UUID). The UUID's RFC-4122 bytes are stored big-endian
    /// in this value, so e.g. `uuid::Uuid::from_u128(game_id)` or
    /// `uuid::Uuid::from_bytes(game_id.to_be_bytes())` will reconstruct it directly.
    pub game_id: u128,
    /// The ShieldBattery user IDs of the players ingame, in the same order as the players in the
    /// replay header. Slots without a ShieldBattery user (e.g. computers) are `0`. See
    /// [`user_id`](Self::user_id) to look up a [`Player`]'s.
    pub user_ids: [u32; 8],
    /// The version of ShieldBattery game logic modifications used to play the game. May not be
    /// present on older replays.
    pub game_logic_version: Option<u16>,
    /// Bitmask of the ShieldBattery game logic fixes that were turned off for this game, e.g. by
    /// a lobby that wanted replays to play back correctly without ShieldBattery. Bit meanings are
    /// defined by `LogicFix` in ShieldBattery's game/src/replay.rs. Not present on older
    /// replays, which had every fix of their `game_logic_version` turned on.
    pub disabled_logic_fixes: Option<u32>,
    /// Whether each player picked Random in the lobby, in the same order as
    /// [`user_ids`](Self::user_ids). The race they were given is the [`race`](crate::Player::race)
    /// of the matching replay header slot. See [`picked_random`](Self::picked_random) to look up a
    /// [`Player`]'s. Not present on older replays.
    pub random_picks: Option<[bool; 8]>,
}

impl ShieldBatteryData {
    /// Returns the ShieldBattery user ID of `player`, or `None` if they don't have one (e.g. a
    /// computer or an observer).
    pub fn user_id(&self, player: &Player) -> Option<u32> {
        self.user_ids
            .get(player_index(player)?)
            .copied()
            .filter(|&id| id != 0)
    }

    /// Returns whether `player` picked Random in the lobby, or `None` if the replay predates
    /// ShieldBattery recording this or `player` isn't in the game (e.g. an observer).
    pub fn picked_random(&self, player: &Player) -> Option<bool> {
        self.random_picks?.get(player_index(player)?).copied()
    }
}

/// The index of `player` in the per-player arrays of [`ShieldBatteryData`]. These follow the
/// replay header's order, and a player's position there is also their [`Player::slot_id`].
fn player_index(player: &Player) -> Option<usize> {
    (!player.is_observer()).then_some(usize::from(player.slot_id))
}

pub fn parse_shieldbattery_section(
    mut data: &[u8],
) -> Result<ShieldBatteryData, ShieldBatteryDataError> {
    let version = data.read_u16::<LE>()?;

    let starcraft_exe_build = data.read_u32::<LE>()?;
    let mut shieldbattery_version = [0; 0x11];
    data.read_exact(&mut shieldbattery_version[..0x10])?;
    let shieldbattery_version = CStr::from_bytes_until_nul(&shieldbattery_version)?
        .to_string_lossy()
        .into_owned();
    let mut team_game_main_players = [0u8; 4];
    data.read_exact(&mut team_game_main_players)?;
    let mut starting_races = [0u8; 12];
    data.read_exact(&mut starting_races)?;
    let starting_races = starting_races.map(Into::into);
    // ShieldBattery's writer stores the UUID's hex digits in canonical RFC-4122 string order
    // (i.e. big-endian), see game/src/replay.rs `write_uuid` in the ShieldBattery repo
    let game_id = data.read_u128::<BE>()?;
    let mut user_ids = [0u32; 8];
    data.read_u32_into::<LE>(&mut user_ids)?;

    let mut parsed = ShieldBatteryData {
        starcraft_exe_build,
        shieldbattery_version,
        team_game_main_players,
        starting_races,
        game_id,
        user_ids,
        game_logic_version: None,
        disabled_logic_fixes: None,
        random_picks: None,
    };
    if version >= 1 {
        parsed.game_logic_version = Some(data.read_u16::<LE>()?);
    }
    if version >= 2 {
        parsed.disabled_logic_fixes = Some(data.read_u32::<LE>()?);
    }
    if version >= 3 {
        // Stored as a bitmask, `1 << player_id` for each player that picked Random
        let picks = data.read_u8()?;
        parsed.random_picks = Some(std::array::from_fn(|i| picks & (1 << i) != 0));
    }

    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_id_matches_shieldbattery_write_uuid() {
        // Payload layout from ShieldBattery's game/src/replay.rs `add_shieldbattery_data`, with
        // the game_id bytes taken from its `write_uuid` unit test vector:
        // "12345678-9abc-def0-1234-56789abcdef0" is written as bytes
        // 12 34 56 78 9a bc de f0 12 34 56 78 9a bc de f0
        let mut data = vec![0u8; 0x58];
        data[0x0..0x2].copy_from_slice(&1u16.to_le_bytes()); // format_version
        data[0x26..0x36].copy_from_slice(&[
            0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc,
            0xde, 0xf0,
        ]);

        let parsed = parse_shieldbattery_section(&data).unwrap();
        assert_eq!(parsed.game_id, 0x12345678_9abc_def0_1234_56789abcdef0);
        assert_eq!(parsed.disabled_logic_fixes, None);
    }

    #[test]
    fn format_2_reads_disabled_logic_fixes() {
        let mut data = vec![0u8; 0x5c];
        data[0x0..0x2].copy_from_slice(&2u16.to_le_bytes()); // format_version
        data[0x56..0x58].copy_from_slice(&7u16.to_le_bytes()); // game_logic_version
        data[0x58..0x5c].copy_from_slice(&0b11u32.to_le_bytes()); // disabled_logic_fixes

        let parsed = parse_shieldbattery_section(&data).unwrap();
        assert_eq!(parsed.game_logic_version, Some(7));
        assert_eq!(parsed.disabled_logic_fixes, Some(0b11));
    }

    #[test]
    fn format_2_missing_disabled_logic_fixes_is_an_error() {
        let mut data = vec![0u8; 0x58];
        data[0x0..0x2].copy_from_slice(&2u16.to_le_bytes()); // format_version

        assert!(parse_shieldbattery_section(&data).is_err());
    }

    #[test]
    fn format_3_reads_random_picks() {
        let mut data = vec![0u8; 0x5d];
        data[0x0..0x2].copy_from_slice(&3u16.to_le_bytes()); // format_version
        data[0x58..0x5c].copy_from_slice(&0b1u32.to_le_bytes()); // disabled_logic_fixes
        data[0x5c] = 0b1000_0101; // random_picks

        let parsed = parse_shieldbattery_section(&data).unwrap();
        assert_eq!(parsed.disabled_logic_fixes, Some(0b1));
        assert_eq!(
            parsed.random_picks,
            Some([true, false, true, false, false, false, false, true])
        );
        // A format 3 section too short to hold the picks is malformed, not "nobody picked Random"
        assert!(parse_shieldbattery_section(&data[..0x5c]).is_err());

        data[0x0..0x2].copy_from_slice(&2u16.to_le_bytes());
        let parsed = parse_shieldbattery_section(&data).unwrap();
        assert_eq!(parsed.random_picks, None);
    }

    #[test]
    fn player_lookups() {
        let mut data = vec![0u8; 0x5d];
        data[0x0..0x2].copy_from_slice(&3u16.to_le_bytes()); // format_version
        data[0x3a..0x3e].copy_from_slice(&25u32.to_le_bytes()); // user_ids[1]
        data[0x5c] = 0b0000_0010; // random_picks
        let parsed = parse_shieldbattery_section(&data).unwrap();

        let player = |slot_id, network_id| Player {
            slot_id,
            network_id,
            player_type: crate::PlayerType::Human,
            race: Race::Zerg,
            team: 0,
            name: "player".into(),
        };
        assert_eq!(parsed.user_id(&player(1, 0)), Some(25));
        assert_eq!(parsed.picked_random(&player(1, 0)), Some(true));
        assert_eq!(parsed.user_id(&player(0, 255)), None);
        assert_eq!(parsed.picked_random(&player(0, 255)), Some(false));
        // Observers aren't in the per-player arrays, whatever their slot ID
        assert_eq!(parsed.user_id(&player(1, 128)), None);
        assert_eq!(parsed.picked_random(&player(1, 128)), None);
        assert_eq!(parsed.picked_random(&player(129, 128)), None);
    }
}
