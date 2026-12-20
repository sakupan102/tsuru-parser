use etherparse::{SlicedPacket, TransportSlice};
use pcap_file::pcap::PcapReader;

use std::{
    collections::BTreeMap,
    env::args_os,
    error::Error,
    fs::File,
    io::{self, BufWriter, Write},
    time::Duration,
};

#[derive(Default)]
struct Level {
    price: u32,
    quantity: u32,
}

struct Payload {
    accepted_time: Duration,
    issue: [u8; 12],
    bids: [Level; 5],
    asks: [Level; 5],
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut reorder = false;
    for arg in args_os().skip(1) {
        match arg.to_str() {
            Some("-r") => reorder = true,
            _ => {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "Unknown argument").into());
            }
        };
    }
    let file = File::open("assets/mdf-kospi200.20110216-0.pcap")?;
    let mut pcap_reader = PcapReader::new(file)?;
    let mut writer = BufWriter::new(io::stdout().lock());
    let mut pending_quotes: BTreeMap<Duration, Payload> = BTreeMap::new();
    while let Some(packet) = pcap_reader.next_packet() {
        let packet = packet?;
        let captured_time = packet.timestamp();
        let parsed_packet = SlicedPacket::from_ethernet(packet.data())?;
        let maybe_udp = parsed_packet.transport;
        let Some(TransportSlice::Udp(udp)) = maybe_udp else {
            continue;
        };
        let dest_port = udp.destination_port();
        if !matches!(dest_port, 15515 | 15516) {
            continue;
        }
        let payload = udp.payload();
        if !is_valid_payload(payload) {
            continue;
        }
        let parsed_payload = parse_payload(payload, &captured_time)?;
        if !reorder {
            write_payload(&parsed_payload, &mut writer)?;
            continue;
        }
        // TODO: popオプションの比較
        while let Some(pending_quote) = pending_quotes.first_entry() {
            if *pending_quote.key() >= captured_time - Duration::from_secs(3) {
                break;
            }
            write_payload(pending_quote.get(), &mut writer)?;
            pending_quote.remove();
        }
        pending_quotes.insert(parsed_payload.accepted_time, parsed_payload);
    }
    for (_, pending_quote) in pending_quotes {
        write_payload(&pending_quote, &mut writer)?;
    }
    Ok(())
}

fn is_valid_payload(payload: &[u8]) -> bool {
    return payload.starts_with(b"B6034") && payload.len() == 215;
}

fn parse_payload(payload: &[u8], captured_time: &Duration) -> Result<Payload, Box<dyn Error>> {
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
    let offset = Duration::from_secs(9 * 3600);
    let day_seconds = 24 * 60 * 60;
    let day = Duration::from_secs(day_seconds);
    let captured_kst = *captured_utc + offset;
    let captured_day = Duration::from_secs(captured_kst.as_secs() / day_seconds * day_seconds);
    let candidate = captured_day + accepted_kst;
    let accepted = if candidate <= captured_kst {
        candidate
    } else {
        candidate - day
    };
    return accepted - offset;
}

fn write_payload(packet: &Payload, writer: &mut impl Write) -> io::Result<()> {
    write!(writer, "{}", String::from_utf8_lossy(&packet.issue))?;
    let kst = packet.accepted_time + Duration::from_hours(9);
    let secs = kst.as_secs();
    write!(
        writer,
        " {:02}:{:02}:{:02}.{:02}",
        (secs / 3600) % 24,
        (secs / 60) % 60,
        secs % 60,
        packet.accepted_time.subsec_millis() / 10,
    )?;
    for bid in packet.bids.iter().rev() {
        write!(writer, " {}@{}", bid.quantity, bid.price)?;
    }

    for ask in &packet.asks {
        write!(writer, " {}@{}", ask.quantity, ask.price)?;
    }

    writeln!(writer)
}
