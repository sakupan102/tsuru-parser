mod capture;
mod output;
mod parser;

use pcap_file::pcap::PcapReader;

use std::{
    collections::BTreeMap,
    env::args_os,
    error::Error,
    fs::File,
    io::{self, BufWriter},
    time::Duration,
};

use crate::{
    capture::quote_udp_payload,
    output::write_payload,
    parser::{Payload, is_valid_payload, parse_payload},
};

const REORDER_WINDOW: Duration = Duration::from_secs(3);

fn main() -> Result<(), Box<dyn Error>> {
    let reorder = parse_reorder_flag()?;
    let file = File::open("assets/mdf-kospi200.20110216-0.pcap")?;
    let mut pcap_reader = PcapReader::new(file)?;
    let mut writer = BufWriter::new(io::stdout().lock());
    let mut pending_quotes: BTreeMap<Duration, Payload> = BTreeMap::new();
    while let Some(packet) = pcap_reader.next_packet() {
        let packet = packet?;
        let captured_time = packet.timestamp();
        let Some(payload) = quote_udp_payload(packet.data())? else {
            continue;
        };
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
            if *pending_quote.key() >= captured_time - REORDER_WINDOW {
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

fn parse_reorder_flag() -> io::Result<bool> {
    let mut reorder = false;
    for arg in args_os().skip(1) {
        match arg.to_str() {
            Some("-r") => reorder = true,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Unknown argument",
                ));
            }
        }
    }
    Ok(reorder)
}
