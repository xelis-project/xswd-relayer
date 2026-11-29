use std::time::Duration;

use clap::Parser;
use human_bytes::human_bytes;
use humantime::{format_duration, parse_duration};
use serde::{Deserialize, Deserializer, Serialize, de};
use xelis_common::prompt::{default_logs_datetime_format, LogLevel, ModuleConfig};

// Functions helpers for serde default values
fn default_filename_log() -> String {
    "xswd-relayer.log".to_owned()
}

fn default_logs_path() -> String {
    "logs/".to_owned()
}

#[derive(Debug, Clone, Parser, Serialize, Deserialize)]
pub struct LogConfig {
    /// Set log level
    #[clap(long, value_enum, default_value_t = LogLevel::Info)]
    #[serde(default)]
    pub log_level: LogLevel,
    /// Set file log level
    /// By default, it will be the same as log level
    #[clap(long, value_enum)]
    pub file_log_level: Option<LogLevel>,
    /// Disable the log file
    #[clap(long)]
    #[serde(default)]
    pub disable_file_logging: bool,
    /// Disable the log filename date based
    /// If disabled, the log file will be named xswd-relayer.log instead of YYYY-MM-DD.xswd-relayer.log
    #[clap(long)]
    #[serde(default)]
    pub disable_file_log_date_based: bool,
    /// Disable the usage of colors in log
    #[clap(long)]
    #[serde(default)]
    pub disable_log_color: bool,
    /// Disable terminal interactive mode
    /// You will not be able to write CLI commands in it or to have an updated prompt
    #[clap(long)]
    #[serde(default)]
    pub disable_interactive_mode: bool,
    /// Enable the log file auto compression
    /// If enabled, the log file will be compressed every day
    /// This will only work if the log file is enabled
    #[clap(long)]
    #[serde(default)]
    pub auto_compress_logs: bool,
    /// Log filename
    /// 
    /// By default filename is xswd-relayer.log.
    /// File will be stored in logs directory, this is only the filename, not the full path.
    /// Log file is rotated every day and has the format YYYY-MM-DD.xswd-relayer.log.
    #[clap(long, default_value_t = default_filename_log())]
    #[serde(default = "default_filename_log")]
    pub filename_log: String,
    /// Logs directory
    /// 
    /// By default it will be logs/ of the current directory.
    /// It must end with a / to be a valid folder.
    #[clap(long, default_value_t = default_logs_path())]
    #[serde(default = "default_logs_path")]
    pub logs_path: String,
    /// Module configuration for logs
    #[clap(long)]
    #[serde(default)]
    pub logs_modules: Vec<ModuleConfig>,
    /// Disable the ascii art at startup
    #[clap(long)]
    #[serde(default)]
    pub disable_ascii_art: bool,
    /// Change the datetime format used by the logger
    #[clap(long, default_value_t = default_logs_datetime_format())]
    #[serde(default = "default_logs_datetime_format")]
    pub datetime_format: String, 
}

const fn default_max_frame_size() -> usize {
    128 * 1024
}

fn parse_frame_size(value: &str) -> Result<usize, &'static str> {
    let value = value.trim();
    let unit_start = value
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(value.len());
    let (amount, unit) = value.split_at(unit_start);
    let multiplier = match unit.to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "kb" => 1_000,
        "mb" => 1_000_000,
        "gb" => 1_000_000_000,
        "kib" => 1 << 10,
        "mib" => 1 << 20,
        "gib" => 1 << 30,
        _ => return Err("expected B, KB, MB, GB, KiB, MiB, or GiB"),
    };

    amount
        .trim_end()
        .parse::<usize>()
        .map_err(|_| "expected a non-negative whole number of bytes or units")?
        .checked_mul(multiplier)
        .ok_or("frame size is too large")
}

fn deserialize_frame_size<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum FrameSize {
        Bytes(usize),
        WithUnit(String),
    }

    match FrameSize::deserialize(deserializer)? {
        FrameSize::Bytes(bytes) => Ok(bytes),
        FrameSize::WithUnit(size) => parse_frame_size(&size).map_err(de::Error::custom),
    }
}

const fn default_keep_alive_interval() -> Duration {
    Duration::from_secs(15)
}

const fn default_session_message_timeout() -> Duration {
    Duration::from_secs(1)
}

const fn default_channel_creation_timeout() -> Duration {
    Duration::from_secs(120)
}

const fn default_disconnection_timeout() -> Duration {
    Duration::from_secs(30)
}

fn default_bind_address() -> String {
    "0.0.0.0:8080".to_owned()
}

#[derive(Debug, Clone, Parser, Serialize, Deserialize)]
pub struct RelayerConfig {
    /// Maximum size of received WebSocket frames (e.g. 131072, 128KiB, or 1MB).
    #[arg(long, value_parser = parse_frame_size, default_value = human_bytes(default_max_frame_size() as f64))]
    #[serde(default = "default_max_frame_size", deserialize_with = "deserialize_frame_size")]
    pub max_frame_size: usize,
    /// Interval at which keep-alive ping messages are sent over the WebSocket connection.
    /// If set, the server will periodically send pings to ensure the connection is still alive.
    #[arg(long, value_parser = parse_duration, default_value = format_duration(default_keep_alive_interval()).to_string())]
    #[serde(with = "humantime_serde", default = "default_keep_alive_interval")]
    pub keep_alive_interval: Duration,
    /// Maximum duration allowed to send a message to a session before timing out.
    /// If a WebSocket message cannot be delivered within this time, the connection will be terminated.
    #[arg(long, value_parser = parse_duration, default_value = format_duration(default_session_message_timeout()).to_string())]
    #[serde(with = "humantime_serde", default = "default_session_message_timeout")]
    pub session_message_timeout: Duration,
    /// Maximum duration before timeout for waiting on the peer to join once a channel has been created.
    /// If no peer is connecting to the channel, the channel is expired and the host connection is closed.
    #[arg(long, value_parser = parse_duration, default_value = format_duration(default_channel_creation_timeout()).to_string())]
    #[serde(with = "humantime_serde", default = "default_channel_creation_timeout")]
    pub channel_creation_timeout: Duration,
    /// Maximum duration to wait for a disconnected peer to reconnect before closing the channel.
    /// If a peer disconnects, messages are paused and the system waits for reconnection within this timeout.
    #[arg(long, value_parser = parse_duration, default_value = format_duration(default_disconnection_timeout()).to_string())]
    #[serde(with = "humantime_serde", default = "default_disconnection_timeout")]
    pub disconnection_timeout: Duration,
    /// IP:Port address to use for listening connections
    #[arg(long, default_value_t = default_bind_address())]
    #[serde(default = "default_bind_address")]
    pub bind_address: String,
}

#[derive(Parser, Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Log configuration
    #[structopt(flatten)]
    pub log: LogConfig,
    /// Relayer configuration
    #[structopt(flatten)]
    pub relayer: RelayerConfig,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_and_serde_accept_frame_sizes_and_durations() {
        for size in ["262144", "256KiB", "256 KiB"] {
            let cli = Config::try_parse_from([
                "xswd-relayer",
                "--max-frame-size",
                size,
                "--session-message-timeout",
                "500ms",
            ])
            .unwrap();
            assert_eq!(cli.relayer.max_frame_size, 262144);
            assert_eq!(cli.relayer.session_message_timeout, Duration::from_millis(500));
        }

        for size in [serde_json::json!(262144), serde_json::json!("256 KiB")] {
            let config: RelayerConfig = serde_json::from_value(serde_json::json!({
                "max_frame_size": size,
                "session_message_timeout": "500ms"
            }))
            .unwrap();
            assert_eq!(config.max_frame_size, 262144);
            assert_eq!(config.session_message_timeout, Duration::from_millis(500));
            assert_eq!(serde_json::to_value(config).unwrap()["max_frame_size"], 262144);
        }
    }

    #[test]
    fn cli_default_is_exact_and_out_of_range_sizes_are_rejected() {
        let config = Config::try_parse_from(["xswd-relayer"]).unwrap();
        assert_eq!(config.relayer.max_frame_size, default_max_frame_size());
        assert!(parse_frame_size(&format!("{} KiB", usize::MAX)).is_err());
    }
}
