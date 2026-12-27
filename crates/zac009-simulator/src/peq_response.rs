//! Offline nominal PEQ frequency-response model.
//!
//! The model now lives in `zac009_analysis::peq_response` so measurement
//! analysis and the simulator share one RBJ implementation. This module
//! re-exports the exact public API, labels and error type previously exposed
//! by `zac009-simulator` (preserving Python parity and all existing tests).
//! It remains an **INFERRED_NOMINAL_MODEL**, not a calibrated hardware
//! measurement.

pub use zac009_analysis::peq_response::{
    Bandwidth, DEFAULT_SAMPLE_RATE_HZ, NominalPeqBandResponse, NominalPeqResponse,
    PEQ_RESPONSE_ASSUMPTIONS, PEQ_RESPONSE_CLASSIFICATION, PEQ_RESPONSE_LABEL, PEQ_RESPONSE_MODEL,
    PeqResponseError, bandwidth_oct_to_q, bandwidth_raw_to_oct, nominal_peq_band_response_db,
    nominal_peq_response_db, nominal_peq_response_delta_db, peq_band_response_db,
    peq_band_response_delta_db, peq_response_db, peq_response_delta_db,
};
