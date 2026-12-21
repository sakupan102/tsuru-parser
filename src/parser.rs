use std::error::Error;
use std::io;
use std::io::Write;
use std::time::Duration;

pub const KST_OFFSET: Duration = Duration::from_secs(9 * 3600);

#[derive(Default)]
pub struct Level {
    pub price: [u8; 5],
    pub quantity: [u8; 7],
}

pub struct Payload {
    pub accepted_time: Duration,
    pub issue: [u8; 12],
    pub bids: [Level; 5],
    pub asks: [Level; 5],
}

impl Payload {
    pub fn emit(&self, writer: &mut impl Write) -> io::Result<()> {
        write!(writer, "{}", String::from_utf8_lossy(&self.issue))?;
        let kst = self.accepted_time + KST_OFFSET;
        let secs = kst.as_secs();
        write!(
            writer,
            " {:02}:{:02}:{:02}.{:02}",
            (secs / 3600) % 24,
            (secs / 60) % 60,
            secs % 60,
            kst.subsec_millis() / 10,
        )?;
        for bid in self.bids.iter().rev() {
            bid.emit(writer)?;
        }

        for ask in &self.asks {
            ask.emit(writer)?;
        }

        writeln!(writer)
    }
}

impl Level {
    pub fn emit(&self, writer: &mut impl Write) -> io::Result<()> {
        writer.write_all(b" ")?;
        writer.write_all(trim_leading_zeros(&self.quantity))?;
        writer.write_all(b"@")?;
        writer.write_all(trim_leading_zeros(&self.price))
    }
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let start = digits
        .iter()
        .position(|&digit| digit != b'0')
        .unwrap_or(digits.len().saturating_sub(1));
    &digits[start..]
}

pub fn is_valid_payload(payload: &[u8]) -> bool {
    payload.starts_with(b"B6034") && payload.len() == 215
}

pub fn parse_payload(payload: &[u8], captured_time: &Duration) -> Result<Payload, Box<dyn Error>> {
    let issue = payload[5..17].try_into()?;
    let bids = parse_levels(&payload[29..89]);
    let asks = parse_levels(&payload[96..156]);
    let accepted_time = parse_timestamp(&payload[206..214]);
    let converted_accepted_time = convert_accepted_time(captured_time, accepted_time);
    Ok(Payload {
        accepted_time: converted_accepted_time,
        issue,
        bids,
        asks,
    })
}

fn parse_levels(levels: &[u8]) -> [Level; 5] {
    let mut parsed_levels: [Level; 5] = Default::default();
    for (level, bytes) in parsed_levels.iter_mut().zip(levels.chunks_exact(12)) {
        level.price.copy_from_slice(&bytes[..5]);
        level.quantity.copy_from_slice(&bytes[5..]);
    }
    parsed_levels
}

fn parse_digits(data: &[u8]) -> u32 {
    let mut value = 0u32;
    for digit in data {
        value = value * 10 + u32::from(digit - b'0');
    }
    value
}

fn parse_timestamp(timestamp_bytes: &[u8]) -> Duration {
    let hours = parse_digits(&timestamp_bytes[..2]);
    let minutes = parse_digits(&timestamp_bytes[2..4]);
    let seconds = parse_digits(&timestamp_bytes[4..6]);
    let centiseconds = parse_digits(&timestamp_bytes[6..8]);
    Duration::new(
        u64::from(hours * 3600 + minutes * 60 + seconds),
        centiseconds * 10_000_000,
    )
}

fn convert_accepted_time(captured_utc: &Duration, accepted_kst: Duration) -> Duration {
    let day_seconds = 24 * 60 * 60;
    let day = Duration::from_secs(day_seconds);
    let captured_kst = *captured_utc + KST_OFFSET;
    let captured_day = Duration::from_secs(captured_kst.as_secs() / day_seconds * day_seconds);
    let candidate = captured_day + accepted_kst;
    let accepted = if candidate <= captured_kst {
        candidate
    } else {
        candidate - day
    };
    accepted - KST_OFFSET
}
