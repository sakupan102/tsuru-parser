use std::io;
use std::io::Write;
use std::time::Duration;

use crate::parser::Payload;

const REORDER_WINDOW: Duration = Duration::from_secs(3);
const QUEUE_SIZE: usize = 301;

pub struct PendingQuotes {
    quotes: [Vec<Payload>; QUEUE_SIZE],
    start: u64,
    end: u64,
}

impl PendingQuotes {
    pub fn new() -> Self {
        Self {
            quotes: std::array::from_fn(|_| Vec::new()),
            start: 0,
            end: 0,
        }
    }

    pub fn enqueue(
        &mut self,
        payload: Payload,
        captured_time: Duration,
        writer: &mut impl Write,
    ) -> io::Result<()> {
        let cutoff = to_centiseconds(captured_time.saturating_sub(REORDER_WINDOW));
        self.output(self.start, cutoff.min(self.end), writer)?;
        let accepted = to_centiseconds(payload.accepted_time);
        self.start = cutoff;
        self.end = self.end.max(accepted + 1);
        self.quotes[to_index(accepted)].push(payload);
        Ok(())
    }

    fn output(&mut self, start: u64, end: u64, writer: &mut impl Write) -> io::Result<()> {
        for time in start..end {
            let bucket = &mut self.quotes[to_index(time)];
            for payload in bucket.iter() {
                payload.emit(writer)?;
            }
            bucket.clear();
        }
        Ok(())
    }

    pub fn clear(&mut self, writer: &mut impl Write) -> io::Result<()> {
        for bucket in &mut self.quotes {
            for payload in bucket.iter() {
                payload.emit(writer)?;
            }
            bucket.clear();
        }
        Ok(())
    }
}

fn to_centiseconds(timestamp: Duration) -> u64 {
    return (timestamp.as_millis() / 10) as u64;
}

fn to_index(timestamp: u64) -> usize {
    return (timestamp % QUEUE_SIZE as u64) as usize;
}
