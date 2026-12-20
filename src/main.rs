mod capture;
mod output;
mod parser;

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::time::Duration;

use pcap_file::pcap::PcapReader;

use crate::parser::Payload;

const REORDER_WINDOW: Duration = Duration::from_secs(3);

fn main() -> Result<(), Box<dyn Error>> {
    let reorder = parse_reorder_flag()?;
    let file = File::open("assets/mdf-kospi200.20110216-0.pcap")?;
    let mut pcap_reader = PcapReader::new(file)?;
    let mut writer = BufWriter::new(io::stdout().lock());
    let mut pending_quotes: BTreeMap<Duration, Vec<Payload>> = BTreeMap::new();
    while let Some(packet) = pcap_reader.next_packet() {
        let packet = packet?;
        let captured_time = packet.timestamp();
        let Some(payload) = capture::quote_udp_payload(packet.data())? else {
            continue;
        };
        if !parser::is_valid_payload(payload) {
            continue;
        }
        let parsed_payload = parser::parse_payload(payload, &captured_time)?;
        if !reorder {
            output::write_payload(&parsed_payload, &mut writer)?;
            continue;
        }
        let cutoff = captured_time.saturating_sub(REORDER_WINDOW);
        while let Some(pending_quote_list) = pending_quotes.first_entry() {
            if *pending_quote_list.key() >= cutoff {
                break;
            }
            for payload in pending_quote_list.get() {
                output::write_payload(payload, &mut writer)?;
            }
            pending_quote_list.remove();
        }
        pending_quotes
            .entry(parsed_payload.accepted_time)
            .or_default()
            .push(parsed_payload);
    }
    for quotes in pending_quotes.into_values() {
        for payload in quotes {
            output::write_payload(&payload, &mut writer)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn parse_reorder_flag() -> io::Result<bool> {
    let mut reorder = false;
    for arg in env::args_os().skip(1) {
        match arg.to_str() {
            Some("-r") => reorder = true,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Unknown argument: {arg:?}"),
                ));
            }
        }
    }
    Ok(reorder)
}
