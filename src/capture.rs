use etherparse::err::packet::SliceError;
use etherparse::{SlicedPacket, TransportSlice};

const ETHERNET_HEADER_LEN: usize = 14;
const IPV4_HEADER_LEN: usize = 20;
const UDP_HEADER_LEN: usize = 8;
const QUOTE_LEN: usize = 215;
const PAYLOAD_OFFSET: usize = ETHERNET_HEADER_LEN + IPV4_HEADER_LEN + UDP_HEADER_LEN;
const QUOTE_FRAME_LEN: usize = PAYLOAD_OFFSET + QUOTE_LEN;
const IP_PACKET_LEN: u16 = (IPV4_HEADER_LEN + UDP_HEADER_LEN + QUOTE_LEN) as u16;
const UDP_PACKET_LEN: u16 = (UDP_HEADER_LEN + QUOTE_LEN) as u16;

pub fn quote_udp_payload(frame: &[u8]) -> Result<Option<&[u8]>, SliceError> {
    match quote_udp_payload_fast(frame) {
        Some(payload) => Ok(Some(payload)),
        None => quote_udp_payload_slow(frame),
    }
}

fn quote_udp_payload_slow(frame: &[u8]) -> Result<Option<&[u8]>, SliceError> {
    let packet = SlicedPacket::from_ethernet(frame)?;
    let Some(TransportSlice::Udp(udp)) = packet.transport else {
        return Ok(None);
    };
    if !matches!(udp.destination_port(), 15515 | 15516) {
        return Ok(None);
    }

    Ok(Some(udp.payload()))
}

fn quote_udp_payload_fast(frame: &[u8]) -> Option<&[u8]> {
    let frame = frame.first_chunk::<QUOTE_FRAME_LEN>()?;
    let valid = (u16::from_be_bytes([frame[12], frame[13]]) == 0x0800) // Untagged IPv4 EtherType.
        & (frame[14] == 0x45) // IPv4 version 4.
        & (frame[23] == 17) // IPv4 protocol number for UDP.
        & (u16::from_be_bytes([frame[20], frame[21]]) & 0x3fff == 0) // No MF flag or fragment offset.
        & (u16::from_be_bytes([frame[16], frame[17]]) == IP_PACKET_LEN) // IPv4 total length.
        & (u16::from_be_bytes([frame[38], frame[39]]) == UDP_PACKET_LEN) // UDP length, including header.
        & matches!(u16::from_be_bytes([frame[36], frame[37]]), 15515 | 15516); // Market data destination port.

    valid.then_some(&frame[PAYLOAD_OFFSET..])
}
