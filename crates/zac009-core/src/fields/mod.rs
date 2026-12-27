//! Bank04 record geometry and typed field codecs.

pub mod crossover;
pub mod globals;
pub mod output;
pub mod peq;
pub mod routing;
pub mod time_alignment;

/// Bank04 group selector used by the transport frames.
pub const BANK04_GROUP: u8 = 4;
/// Number of Bank04 output blocks.
pub const BLOCK_COUNT: usize = 10;
/// Bank04 block size in bytes.
pub const BLOCK_SIZE: usize = 296;
/// Bank04 record size in bytes.
pub const RECORD_SIZE: usize = 8;
/// Records per Bank04 block (`r00..r36`).
pub const RECORDS_PER_BLOCK: usize = 37;
/// Combined globals blob size (`G0 + G1 + G2`).
pub const GLOBALS_SIZE: usize = 24;
