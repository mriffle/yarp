use std::path::PathBuf;

use clap::Parser;

use crate::error::YarpError;

/// Largest accepted candidate count for a single shuffled peptide.
pub const MAX_SHUFFLES: usize = 100_000;

/// Supported decoy-generation algorithms.
#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub enum DecoyMethod {
    /// Generate deterministic constrained shuffled peptides.
    Shuffle,
    /// Generate deterministic constrained pseudo-reversed peptides.
    Reverse,
}

/// Supported proteases.
#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum)]
pub enum Protease {
    /// Trypsin with cleavage after K/R except before P and zero missed cleavages.
    Trypsin,
}

/// Parsed command-line configuration.
#[derive(Clone, Debug, Parser)]
#[command(name = "yarp")]
#[command(
    author,
    version,
    about = "Protease-aware target-decoy FASTA generation"
)]
#[command(arg_required_else_help = true)]
pub struct Config {
    /// Input FASTA file.
    #[arg(long = "fasta-file", value_name = "FILE", required = true)]
    pub fasta_file: PathBuf,

    /// Decoy generation method.
    #[arg(long, value_enum, default_value_t = DecoyMethod::Reverse)]
    pub decoy_method: DecoyMethod,

    /// Prefix for decoy sequence headers.
    #[arg(long, default_value = "DECOY_")]
    pub decoy_prefix: String,

    /// Global seed used to derive a stable peptide-local shuffle seed.
    #[arg(long, default_value_t = 1337)]
    pub seed: u64,

    /// Protease used for in-silico digestion.
    #[arg(long, value_enum, default_value_t = Protease::Trypsin)]
    pub protease: Protease,

    /// Number of candidate shuffles evaluated for each peptide.
    #[arg(long, default_value_t = 1)]
    pub num_shuffles: usize,

    /// Optional persistent diagnostic log path.
    #[arg(long, value_name = "FILE")]
    pub log_file: Option<PathBuf>,
}

impl Config {
    /// Validate options that cannot be expressed by Clap's type parser.
    ///
    /// # Errors
    ///
    /// Returns [`YarpError::Configuration`] for an invalid prefix or shuffle
    /// count. Input existence is checked when the application opens the file.
    pub fn validate(&self) -> Result<(), YarpError> {
        validate_generation_fields(&self.decoy_prefix, self.num_shuffles, "--num-shuffles")
    }
}

/// Scientific configuration independent of filesystem paths.
// The suffix distinguishes library generation options from parsed CLI Config.
#[allow(clippy::module_name_repetitions)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenerationConfig {
    /// Decoy-generation algorithm.
    pub decoy_method: DecoyMethod,
    /// Prefix applied exactly once to target headers.
    pub decoy_prefix: String,
    /// Global user-visible seed.
    pub seed: u64,
    /// Selected digestion rule.
    pub protease: Protease,
    /// Candidate count for shuffle selection.
    pub num_shuffles: usize,
}

impl GenerationConfig {
    /// Validate the prefix and bounded candidate count.
    ///
    /// # Errors
    ///
    /// Returns [`YarpError::Configuration`] when direct library construction
    /// bypassed a required generation invariant.
    pub fn validate(&self) -> Result<(), YarpError> {
        validate_generation_fields(&self.decoy_prefix, self.num_shuffles, "num_shuffles")
    }
}

impl TryFrom<&Config> for GenerationConfig {
    type Error = YarpError;

    fn try_from(config: &Config) -> Result<Self, Self::Error> {
        config.validate()?;
        Ok(Self {
            decoy_method: config.decoy_method,
            decoy_prefix: config.decoy_prefix.clone(),
            seed: config.seed,
            protease: config.protease,
            num_shuffles: config.num_shuffles,
        })
    }
}

fn validate_generation_fields(
    decoy_prefix: &str,
    num_shuffles: usize,
    shuffle_name: &str,
) -> Result<(), YarpError> {
    if decoy_prefix.is_empty() {
        return Err(YarpError::Configuration {
            message: "the decoy prefix must not be empty".to_owned(),
        });
    }
    if decoy_prefix
        .chars()
        .any(|character| character == '>' || character.is_control() || character.is_whitespace())
    {
        return Err(YarpError::Configuration {
            message: "the decoy prefix must not contain '>', control characters, or whitespace"
                .to_owned(),
        });
    }
    if num_shuffles == 0 {
        return Err(YarpError::Configuration {
            message: format!("{shuffle_name} must be at least one"),
        });
    }
    if num_shuffles > MAX_SHUFFLES {
        return Err(YarpError::Configuration {
            message: format!("{shuffle_name} must not exceed {MAX_SHUFFLES}"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Config, DecoyMethod, GenerationConfig, Protease, MAX_SHUFFLES};
    use clap::Parser;

    fn config() -> Config {
        Config {
            fasta_file: "input.fasta".into(),
            decoy_method: DecoyMethod::Reverse,
            decoy_prefix: "DECOY_".to_owned(),
            seed: 1337,
            protease: Protease::Trypsin,
            num_shuffles: 1,
            log_file: None,
        }
    }

    #[test]
    fn rejects_zero_shuffles() {
        let mut value = config();
        value.num_shuffles = 0;
        assert!(value.validate().is_err());
    }

    #[test]
    fn rejects_excessive_shuffles() {
        let mut value = config();
        value.num_shuffles = MAX_SHUFFLES + 1;
        assert!(value.validate().is_err());
    }

    #[test]
    fn rejects_unsafe_prefixes() {
        for prefix in ["", ">DECOY_", "DECOY PREFIX"] {
            let mut value = config();
            prefix.clone_into(&mut value.decoy_prefix);
            assert!(value.validate().is_err(), "prefix should fail: {prefix:?}");
        }
    }

    #[test]
    fn clap_uses_documented_defaults() {
        let parsed = Config::try_parse_from(["yarp", "--fasta-file", "input.fasta"])
            .expect("the documented minimal command should parse");
        assert_eq!(parsed.decoy_method, DecoyMethod::Reverse);
        assert_eq!(parsed.decoy_prefix, "DECOY_");
        assert_eq!(parsed.seed, 1337);
        assert_eq!(parsed.protease, Protease::Trypsin);
        assert_eq!(parsed.num_shuffles, 1);
    }

    #[test]
    fn direct_generation_configuration_cannot_bypass_validation() {
        let generation = GenerationConfig {
            decoy_method: DecoyMethod::Shuffle,
            decoy_prefix: "DECOY_\n".to_owned(),
            seed: u64::MAX,
            protease: Protease::Trypsin,
            num_shuffles: MAX_SHUFFLES,
        };
        assert!(generation.validate().is_err());
    }
}
