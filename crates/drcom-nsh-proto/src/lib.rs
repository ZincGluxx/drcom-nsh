//! Strongly-typed JSON-lines IPC protocol between `drcom-nsh-host` and
//! `drcom-nsh-ui`.
//!
//! Each frame is one compact UTF-8 JSON object terminated by `\n`, capped at
//! [`MAX_LINE_BYTES`] (1 MiB) on both read and write. Connections authenticate
//! first with a 256-bit OS-random session token compared in constant time via
//! [`verify_token`].

pub mod framing;
pub mod messages;
pub mod token;

pub use framing::{MAX_LINE_BYTES, ProtoError, read_frame, read_line_limited, write_frame};
pub use messages::{AdapterChoice, BootstrapData, ClientFrame, HostEvent, ServerFrame};
pub use token::{TOKEN_BYTES, TOKEN_HEX_LEN, generate_session_token, verify_token};

/// Protocol identifier for the host/UI IPC channel.
pub const PROTOCOL_NAME: &str = "drcom-nsh-ipc";

/// Wire protocol version for [`ClientFrame`] / [`ServerFrame`].
pub const PROTOCOL_VERSION: u32 = 1;

/// Environment variable carrying the loopback IPC address (`127.0.0.1:<port>`).
pub const ENV_IPC_ADDR: &str = "DRCOM_NSH_IPC_ADDR";

/// Environment variable carrying the hex-encoded 256-bit session auth token.
pub const ENV_IPC_TOKEN: &str = "DRCOM_NSH_IPC_TOKEN";

/// Environment variable selecting isolated/test mode (no OS persistence/network).
pub const ENV_ISOLATED: &str = "DRCOM_NSH_ISOLATED";

/// Environment variable overriding UI theme selection.
pub const ENV_THEME: &str = "DRCOM_THEME";
