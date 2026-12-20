use std::io::{self, Write};

use crate::parser::{KST_OFFSET, Level, Payload};

/// Writes one quote in KST, with bids in reverse order followed by asks.
pub fn write_payload(payload: &Payload, writer: &mut impl Write) -> io::Result<()> {
    write!(writer, "{}", String::from_utf8_lossy(&payload.issue))?;
    let kst = payload.accepted_time + KST_OFFSET;
    let secs = kst.as_secs();
    write!(
        writer,
        " {:02}:{:02}:{:02}.{:02}",
        (secs / 3600) % 24,
        (secs / 60) % 60,
        secs % 60,
        kst.subsec_millis() / 10,
    )?;
    for bid in payload.bids.iter().rev() {
        write_level(bid, writer)?;
    }

    for ask in &payload.asks {
        write_level(ask, writer)?;
    }

    writeln!(writer)
}

fn write_level(level: &Level, writer: &mut impl Write) -> io::Result<()> {
    writer.write_all(b" ")?;
    writer.write_all(trim_leading_zeros(&level.quantity))?;
    writer.write_all(b"@")?;
    writer.write_all(trim_leading_zeros(&level.price))
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let start = digits
        .iter()
        .position(|&digit| digit != b'0')
        .unwrap_or(digits.len().saturating_sub(1));
    &digits[start..]
}
