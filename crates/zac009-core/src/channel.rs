//! Typed public channel IDs and routing lane normalization.
//!
//! `ChannelId` is the single public-to-internal conversion point mirroring
//! Python `zac009.core.normalize_channel`: public channels are `H1..H10`
//! (case-insensitive, optional surrounding whitespace) and map to internal
//! Bank04 blocks `0..=9`. `0`, `11+`, bool-like strings and non-ASCII digits
//! are rejected.
//!
//! [`normalize_lanes`] mirrors `zac009.core.normalize_lanes`: lane indices must
//! be in `0..=7`, unique and sortable into ascending order.

use std::fmt;
use std::str::FromStr;

use crate::error::CoreError;
use crate::fields::routing::LANES as ROUTE_LANE_COUNT;

/// Number of public channels (`H1..H10`).
pub const CHANNEL_COUNT: u8 = 10;
/// Minimum public channel number.
pub const CHANNEL_MIN: u8 = 1;
/// Maximum public channel number.
pub const CHANNEL_MAX: u8 = CHANNEL_COUNT;
/// Number of routing lanes in one output row.
pub const LANE_COUNT: usize = ROUTE_LANE_COUNT;

/// Validated public channel identifier `H1..H10`.
///
/// The inner value is the public channel number `1..=10`; use
/// [`Self::block_index`] for the internal Bank04 block `0..=9`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChannelId(u8);

impl ChannelId {
    /// Construct from a public channel number `1..=10`.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidArgument`] for `0` or values above `10`;
    /// internal block indices `0..=9` are not accepted as public channel IDs.
    pub fn new(number: u8) -> Result<Self, CoreError> {
        if (CHANNEL_MIN..=CHANNEL_MAX).contains(&number) {
            Ok(Self(number))
        } else {
            Err(CoreError::InvalidArgument(format!(
                "channel index {number} outside public range H1..H10 (1..=10); internal block \
                 index 0 is not a public channel id and values > 10 are rejected"
            )))
        }
    }

    /// Parse a public channel ID string (`1..=10`, `H1..=H10`, case-insensitive).
    ///
    /// Surrounding whitespace is ignored like the Python reference. Boolean-like
    /// strings (`"true"`, `"false"`), signed values, empty strings, `H0`, `H11`
    /// and non-ASCII digits are rejected.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidArgument`] when the text is not a public
    /// channel ID in `H1..=H10`.
    pub fn parse(text: &str) -> Result<Self, CoreError> {
        let trimmed = text.trim();
        let upper = trimmed.to_ascii_uppercase();
        let digits = upper.strip_prefix('H').unwrap_or(upper.as_str());
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(CoreError::InvalidArgument(format!(
                "channel index {text:?} is not a public channel id (1..=10 or \"H1\"..\"H10\")"
            )));
        }
        let number: u32 = digits.parse().map_err(|_| {
            CoreError::InvalidArgument(format!(
                "channel index {text:?} is not a public channel id (1..=10 or \"H1\"..\"H10\")"
            ))
        })?;
        if !(u32::from(CHANNEL_MIN)..=u32::from(CHANNEL_MAX)).contains(&number) {
            return Err(CoreError::InvalidArgument(format!(
                "channel index {text:?} outside public range H1..H10 (1..=10); internal block \
                 index 0..9 is not a public channel id and block >= 10 is rejected"
            )));
        }
        u8::try_from(number)
            .map(Self)
            .map_err(|_| CoreError::InvalidArgument("channel index out of range".to_owned()))
    }

    /// Public channel number `1..=10`.
    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }

    /// Internal Bank04 block index `0..=9` (`number - 1`).
    #[must_use]
    pub const fn block_index(self) -> u8 {
        self.0 - 1
    }

    /// Canonical public label (`H1`..`H10`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self.0 {
            1 => "H1",
            2 => "H2",
            3 => "H3",
            4 => "H4",
            5 => "H5",
            6 => "H6",
            7 => "H7",
            8 => "H8",
            9 => "H9",
            10 => "H10",
            _ => "H?",
        }
    }
}

impl fmt::Display for ChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl FromStr for ChannelId {
    type Err = CoreError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

/// Validate and normalize a routing lane index set.
///
/// Lane indices must be in `0..=7`, unique, and are returned sorted ascending,
/// matching Python `normalize_lanes`. An empty set is valid.
///
/// # Errors
///
/// Returns [`CoreError::InvalidArgument`] for an out-of-range lane, duplicate
/// lane, or when the set exceeds the eight available lanes.
pub fn normalize_lanes(lanes: &[i64]) -> Result<Vec<u8>, CoreError> {
    if lanes.len() > LANE_COUNT {
        return Err(CoreError::InvalidArgument(format!(
            "routing lane set has {} entries; at most {LANE_COUNT} unique lanes 0..=7 are allowed",
            lanes.len()
        )));
    }
    let mut out = Vec::with_capacity(lanes.len());
    for &lane in lanes {
        if !(0..=i64::try_from(LANE_COUNT - 1).unwrap_or(i64::MAX)).contains(&lane) {
            return Err(CoreError::InvalidArgument(format!(
                "route lane {lane} outside 0..={}",
                LANE_COUNT - 1
            )));
        }
        let lane =
            u8::try_from(lane).map_err(|_| CoreError::InvalidArgument("route lane".to_owned()))?;
        if out.contains(&lane) {
            return Err(CoreError::InvalidArgument(format!(
                "duplicate route lane {lane}"
            )));
        }
        out.push(lane);
    }
    out.sort_unstable();
    Ok(out)
}
