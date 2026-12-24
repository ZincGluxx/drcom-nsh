//! Bounded JSON-lines framing (max 1 MiB UTF-8 line, `\n`-delimited).

use std::fmt;
use std::io::{self, BufRead, Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Maximum size of one JSON frame, in bytes, excluding the trailing newline.
pub const MAX_LINE_BYTES: usize = 1024 * 1024;

/// Maximum bytes drained when discarding an oversized incoming line.
const MAX_DRAIN_BYTES: usize = 16 * 1024 * 1024;

/// Scratch buffer size when draining an oversized incoming line.
const DRAIN_CHUNK_BYTES: usize = 64 * 1024;

/// Errors produced by framing, token generation, or JSON serialization.
#[derive(Debug)]
pub enum ProtoError {
    /// Underlying I/O error.
    Io(io::Error),
    /// JSON serialization/deserialization error.
    Json(serde_json::Error),
    /// Incoming line exceeded [`MAX_LINE_BYTES`].
    LineTooLarge {
        /// Whether the reader was drained to the next line boundary.
        recovered: bool,
    },
    /// Outgoing frame exceeded [`MAX_LINE_BYTES`].
    FrameTooLarge { len: usize },
    /// Incoming line contained invalid UTF-8.
    InvalidUtf8,
    /// OS CSPRNG failure when generating a session token.
    Random(String),
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "IPC I/O error: {err}"),
            Self::Json(err) => write!(f, "IPC JSON error: {err}"),
            Self::LineTooLarge { recovered } => {
                if *recovered {
                    write!(f, "IPC line exceeds {MAX_LINE_BYTES} bytes")
                } else {
                    write!(
                        f,
                        "IPC line exceeds {MAX_LINE_BYTES} bytes (stream unrecoverable)"
                    )
                }
            }
            Self::FrameTooLarge { len } => {
                write!(f, "IPC frame of {len} bytes exceeds {MAX_LINE_BYTES} bytes")
            }
            Self::InvalidUtf8 => f.write_str("IPC line is not valid UTF-8"),
            Self::Random(err) => write!(f, "OS CSPRNG error: {err}"),
        }
    }
}

impl std::error::Error for ProtoError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Json(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for ProtoError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<serde_json::Error> for ProtoError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

/// Serializes `frame` as one compact UTF-8 JSON line terminated by `\n` and
/// flushes `writer`.
pub fn write_frame<W: Write, T: Serialize>(writer: &mut W, frame: &T) -> Result<(), ProtoError> {
    let mut encoded = serde_json::to_vec(frame)?;
    if encoded.len() > MAX_LINE_BYTES {
        return Err(ProtoError::FrameTooLarge { len: encoded.len() });
    }
    encoded.push(b'\n');
    writer.write_all(&encoded)?;
    writer.flush()?;
    Ok(())
}

/// Reads and deserializes one JSON line frame from `reader`.
///
/// Returns `Ok(None)` on clean EOF.
pub fn read_frame<R: BufRead, T: DeserializeOwned>(
    reader: &mut R,
) -> Result<Option<T>, ProtoError> {
    let Some(line) = read_line_limited(reader)? else {
        return Ok(None);
    };
    let frame = serde_json::from_str(&line)?;
    Ok(Some(frame))
}

/// Reads one newline-terminated UTF-8 line without buffering more than
/// [`MAX_LINE_BYTES`] + 2 bytes.
///
/// Strips a trailing `\n` (and optional `\r`). Returns `Ok(None)` at clean EOF.
/// On an oversized line, drains up to a bounded cap so the stream may recover.
pub fn read_line_limited<R: BufRead>(reader: &mut R) -> Result<Option<String>, ProtoError> {
    let mut buffer = Vec::new();
    loop {
        let limit = MAX_LINE_BYTES + 2 - buffer.len();
        let read = reader
            .by_ref()
            .take(limit as u64)
            .read_until(b'\n', &mut buffer)?;
        if read == 0 {
            if buffer.is_empty() {
                return Ok(None);
            }
            return finish_line(buffer).map(Some);
        }
        if buffer.last() == Some(&b'\n') {
            return finish_line(buffer).map(Some);
        }
        if buffer.len() >= MAX_LINE_BYTES + 2 {
            break;
        }
    }

    let recovered = drain_line(reader)?;
    Err(ProtoError::LineTooLarge { recovered })
}

fn finish_line(mut buffer: Vec<u8>) -> Result<String, ProtoError> {
    if buffer.last() == Some(&b'\n') {
        buffer.pop();
    }
    if buffer.last() == Some(&b'\r') {
        buffer.pop();
    }
    if buffer.len() > MAX_LINE_BYTES {
        return Err(ProtoError::LineTooLarge { recovered: true });
    }
    String::from_utf8(buffer).map_err(|_| ProtoError::InvalidUtf8)
}

fn drain_line<R: BufRead>(reader: &mut R) -> Result<bool, io::Error> {
    let mut discarded = 0usize;
    let mut scratch = Vec::new();
    loop {
        scratch.clear();
        let read = reader
            .by_ref()
            .take(DRAIN_CHUNK_BYTES as u64)
            .read_until(b'\n', &mut scratch)?;
        if read == 0 || scratch.last() == Some(&b'\n') {
            return Ok(true);
        }
        discarded = discarded.saturating_add(read);
        if discarded >= MAX_DRAIN_BYTES {
            return Ok(false);
        }
    }
}
