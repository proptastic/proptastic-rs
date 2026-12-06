//! A small parser for a made-up message format, the code a property would test. Its branches wait
//! on the kinds of value decision 71's comparison hooks are for: single bytes, a `match`, a 4-byte
//! and a 15-byte slice, a `u32` and a `u64` constant.
//!
//! A message is `PT`, the version 3, a kind byte, then:
//! - `0x01` ping: `PING`;
//! - `0x02` data: a big-endian `u16` length, that many bytes, and a big-endian `u32` checksum, the
//!   bytes' sum, or `0xCAFEF00D`, which skips the check;
//! - `0x10` subscribe: a topic, the rest of the input, where `proptastic/fuzz` is special;
//! - `0x7f` close: a big-endian `u64` token, where `0x0123_4567_89AB_CDEF` is special.
//!
//! ```
//! assert_eq!(parser::parse(b"PT\x03\x01PING"), Ok(parser::Message::Ping));
//! ```

/// A parsed message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Ping,
    Data(Vec<u8>),
    Unchecked(Vec<u8>),
    Subscribe(Vec<u8>),
    Admin,
    Close(u64),
    Shutdown,
}

/// Why an input isn't a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Magic,
    Version,
    Kind,
    Short,
    Ping,
    Checksum,
}

/// The checksum that skips the check.
pub const UNCHECKED: u32 = 0xCAFE_F00D;
/// The token that shuts down.
pub const SHUTDOWN: u64 = 0x0123_4567_89AB_CDEF;
/// The topic that's special.
pub const ADMIN_TOPIC: &[u8] = b"proptastic/fuzz";

/// Parses one message.
pub fn parse(input: &[u8]) -> Result<Message, Error> {
    if input.len() < 4 || input[0] != b'P' || input[1] != b'T' {
        return Err(Error::Magic);
    }
    if input[2] != 3 {
        return Err(Error::Version);
    }
    let body = &input[4..];
    match input[3] {
        0x01 => ping(body),
        0x02 => data(body),
        0x10 => Ok(subscribe(body)),
        0x7f => close(body),
        _ => Err(Error::Kind),
    }
}

fn ping(body: &[u8]) -> Result<Message, Error> {
    if body == b"PING" {
        Ok(Message::Ping)
    } else {
        Err(Error::Ping)
    }
}

fn data(body: &[u8]) -> Result<Message, Error> {
    let length_bytes = body.get(..2).ok_or(Error::Short)?;
    let length = usize::from(u16::from_be_bytes([length_bytes[0], length_bytes[1]]));
    let payload = body.get(2..2 + length).ok_or(Error::Short)?;
    let checksum_bytes = body.get(2 + length..2 + length + 4).ok_or(Error::Short)?;
    let checksum = u32::from_be_bytes([
        checksum_bytes[0],
        checksum_bytes[1],
        checksum_bytes[2],
        checksum_bytes[3],
    ]);
    if checksum == UNCHECKED {
        Ok(Message::Unchecked(payload.to_vec()))
    } else if checksum == sum(payload) {
        Ok(Message::Data(payload.to_vec()))
    } else {
        Err(Error::Checksum)
    }
}

fn subscribe(topic: &[u8]) -> Message {
    if topic == ADMIN_TOPIC {
        Message::Admin
    } else {
        Message::Subscribe(topic.to_vec())
    }
}

fn close(body: &[u8]) -> Result<Message, Error> {
    let token_bytes: [u8; 8] = body.try_into().map_err(|_| Error::Short)?;
    let token = u64::from_be_bytes(token_bytes);
    if token == SHUTDOWN {
        Ok(Message::Shutdown)
    } else {
        Ok(Message::Close(token))
    }
}

fn sum(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0u32, |total, byte| total.wrapping_add(u32::from(*byte)))
}

/// Writes a message as `parse` reads it.
pub fn encode(message: &Message) -> Vec<u8> {
    let mut out = b"PT\x03".to_vec();
    match message {
        Message::Ping => {
            out.push(0x01);
            out.extend_from_slice(b"PING");
        }
        Message::Data(payload) | Message::Unchecked(payload) => {
            out.push(0x02);
            out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
            out.extend_from_slice(payload);
            let checksum = match message {
                Message::Unchecked(_) => UNCHECKED,
                _ => sum(payload),
            };
            out.extend_from_slice(&checksum.to_be_bytes());
        }
        Message::Subscribe(topic) => {
            out.push(0x10);
            out.extend_from_slice(topic);
        }
        Message::Admin => {
            out.push(0x10);
            out.extend_from_slice(ADMIN_TOPIC);
        }
        Message::Close(token) => {
            out.push(0x7f);
            out.extend_from_slice(&token.to_be_bytes());
        }
        Message::Shutdown => {
            out.push(0x7f);
            out.extend_from_slice(&SHUTDOWN.to_be_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// The library's own unit-test binary links the callbacks through the dev-dependency too.
    #[test]
    fn the_unit_test_binary_sees_its_own_counters() {
        let edges: usize = probes::counters().iter().map(|module| module.len()).sum();
        if let Some(dir) = std::env::var_os("FACTS_DIR") {
            let scenario = std::env::var("FACTS_SCENARIO").unwrap_or_default();
            let line = format!("{scenario}\tunit_test_edges\t{edges}\n");
            let path = std::path::Path::new(&dir).join("facts.tsv");
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .unwrap();
            std::io::Write::write_all(&mut file, line.as_bytes()).unwrap();
        }
        assert_eq!(super::parse(b"PT\x03\x01PING"), Ok(super::Message::Ping));
    }
}
