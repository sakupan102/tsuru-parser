# tsuru-parser

A Rust market data parser for KOSPI 200 quote messages.

## Usage

With stable Rust installed, run the following commands from the repository root. The parser reads the supplied PCAP file at `assets/mdf-kospi200.20110216-0.pcap` and writes quotes to standard output.

### Capture order

```sh
cargo run --release
```

### Acceptance-time order

```sh
cargo run --release -- -r
```

## Implementation Notes

See [Implementation Notes](IMPLEMENTATION.md) for implementation details and performance measurements.
