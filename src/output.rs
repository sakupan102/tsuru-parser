use std::io::{self, Write};

use crate::parser::{KST_OFFSET, Payload};

pub fn write_payload(packet: &Payload, writer: &mut impl Write) -> io::Result<()> {
    write!(writer, "{}", String::from_utf8_lossy(&packet.issue))?;
    let kst = packet.accepted_time + KST_OFFSET;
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
