use std::{error::Error, time::Duration};

pub const KST_OFFSET: Duration = Duration::from_secs(9 * 3600);

#[derive(Default)]
pub struct Level {
    pub price: u32,
    pub quantity: u32,
}

pub struct Payload {
    pub accepted_time: Duration,
    pub issue: [u8; 12],
    pub bids: [Level; 5],
    pub asks: [Level; 5],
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

// TODO: RVOが働いているか調べる。
fn parse_levels(levels: &[u8]) -> [Level; 5] {
    let mut offset = 0;
    let mut parsed_levels: [Level; 5] = Default::default();
    // TODO:そもそもintに変換すべきかという問題を検討。
    for i in 0..5 {
        let price = parse_digits(&levels[offset..offset + 5]);
        let quantity = parse_digits(&levels[offset + 5..offset + 12]);
        offset += 12;
        parsed_levels[i] = Level { quantity, price };
    }
    return parsed_levels;
}

fn parse_digits(data: &[u8]) -> u32 {
    let mut quantity: u32 = 0;
    for digit in data {
        quantity = quantity * 10 + u32::from(digit - b'0');
    }
    return quantity;
}

// TODO: ここもRVOが働くのか調べる。
fn parse_timestamp(timestamp_bytes: &[u8]) -> Duration {
    let hours = parse_digits(&timestamp_bytes[..2]);
    let minutes = parse_digits(&timestamp_bytes[2..4]);
    let seconds = parse_digits(&timestamp_bytes[4..6]);
    let centiseconds = parse_digits(&timestamp_bytes[6..8]);
    return Duration::new(
        (hours * 3600 + minutes * 60 + seconds).into(),
        centiseconds * 10_000_000,
    );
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
    return accepted - KST_OFFSET;
}
