#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(
    not(test),
    deny(
        clippy::expect_used,
        clippy::panic,
        clippy::unwrap_used,
        clippy::wildcard_enum_match_arm
    )
)]

//! Protease-aware, deterministic target-decoy FASTA generation.
//!
//! The library exposes strict streaming FASTA processing, zero-missed-cleavage
//! tryptic digestion, constrained pseudo-reverse/shuffle generation, and the
//! versioned fragment-ion scoring model used for shuffle selection.

/// Command-line and scientific configuration.
pub mod config;
/// Constrained decoy generation.
pub mod decoy_generation;
/// Typed domain and I/O errors.
pub mod error;
/// Strict streaming FASTA processing and serialization.
pub mod fasta_processing;
/// Fixed-unit fragment-ion calculation and scoring.
pub mod fragment_masses;
/// Protease cleavage and digestion.
pub mod protease;
mod sequence;

pub use config::{Config, DecoyMethod, GenerationConfig, Protease};
pub use decoy_generation::{generate_decoy, DecoyResult, ALGORITHM_VERSION};
pub use error::YarpError;
pub use fasta_processing::{process_fasta, write_report, ProcessReport};
pub use fragment_masses::{
    fragment_ions, residue_mass_micro_da, shared_fragment_score, FragmentIons,
    MASS_TOLERANCE_MICRO_DA, SCORING_VERSION,
};
pub use protease::{cleaves_after, digest_sequence, Peptide};
