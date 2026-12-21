mod capture;
mod parser;
mod queue;

use std::env;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufWriter, Write};

use pcap_file::pcap::PcapReader;

use crate::queue::PendingQuotes;

fn main() -> Result<(), Box<dyn Error>> {
    let reorder = parse_reorder_flag()?;
    let file = File::open("assets/mdf-kospi200.20110216-0.pcap")?;
    let mut pcap_reader = PcapReader::new(file)?;
    let mut writer = BufWriter::new(io::stdout().lock());
    let mut pending_quotes = PendingQuotes::new();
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
        pending_quotes.enqueue(parsed_payload, captured_time, &mut writer)?;
    }
    pending_quotes.clear(&mut writer)?;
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
