use etherparse::{SlicedPacket, TransportSlice, err::packet::SliceError};

pub fn quote_udp_payload(frame: &[u8]) -> Result<Option<&[u8]>, SliceError> {
    let packet = SlicedPacket::from_ethernet(frame)?;
    let Some(TransportSlice::Udp(udp)) = packet.transport else {
        return Ok(None);
    };
    if !matches!(udp.destination_port(), 15515 | 15516) {
        return Ok(None);
    }

    Ok(Some(udp.payload()))
}
