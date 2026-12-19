use std::{
    error::Error,
    fs::File,
    io::{self, BufWriter, Write},
    time::Duration,
};

use etherparse::{SlicedPacket, TransportSlice};
use pcap_file::pcap::PcapReader;

#[derive(Default)]
struct Level {
    price: u32,
    quantity: u32,
}

// TODO: bids, asksは固定長なのでarrayを用意する。
struct Payload {
    accepted_time: Duration,
    issue: [u8; 12],
    bids: [Level; 5],
    asks: [Level; 5],
}

fn main() -> Result<(), Box<dyn Error>> {
    let file = File::open("assets/mdf-kospi200.20110216-0.pcap")?;
    let mut pcap_reader = PcapReader::new(file)?;
    while let Some(packet) = pcap_reader.next_packet() {
        let packet = packet.unwrap();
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
        let parsed_payload = parse_payload(payload);
        let mut writer = BufWriter::new(io::stdout().lock());
        write_payload(&parsed_payload, &mut writer)?;
    }

    Ok(())
}

fn is_valid_payload(payload: &[u8]) -> bool {
    return payload.starts_with(b"B6034") && payload.len() == 215;
}

fn parse_payload(payload: &[u8]) -> Payload {
    // エラー処理をちゃんとやる。
    let issue = payload[5..17].try_into().expect("12-byte issue code");
    let bids = parse_levels(&payload[29..89]);
    let asks = parse_levels(&payload[96..156]);
    let accepted_time = parse_timestamps(&payload[206..214]);
    return Payload {
        accepted_time,
        issue,
        bids,
        asks,
    };
}

// levelのarrayがコピーされていないか調べる
// RVOが働いているか？
fn parse_levels(levels: &[u8]) -> [Level; 5] {
    let mut offset = 0;
    let mut parsed_levels: [Level; 5] = Default::default();
    // TODO:そもそもintに変換すべきかという問題を検討。
    for i in 0..5 {
        let quantity = parse_digits(&levels[offset..offset + 5]);
        let price = parse_digits(&levels[offset + 5..offset + 12]);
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

// quote accepted timeは KSTなのでUTCに変換。
fn parse_timestamps(timestamp_bytes: &[u8]) -> Duration {
    let hours = parse_digits(&timestamp_bytes[..2]);
    let minutes = parse_digits(&timestamp_bytes[2..4]);
    let seconds = parse_digits(&timestamp_bytes[4..6]);
    let centiseconds = parse_digits(&timestamp_bytes[6..8]);
    return Duration::new(
        (hours * 3600 + minutes * 60 + seconds).into(),
        centiseconds * 10_000_000,
    );
}

fn write_payload(packet: &Payload, writer: &mut impl Write) -> io::Result<()> {
    write!(writer, "{}", String::from_utf8_lossy(&packet.issue))?;
    let secs = packet.accepted_time.as_secs();
    write!(
        writer,
        " {:02}:{:02}:{:02}.{:02}",
        secs / 3600,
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
