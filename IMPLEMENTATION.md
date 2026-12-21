# Implementation Notes

## Reordering

Market data sent by the exchange over UDP may arrive out of order. The `-r` option therefore outputs quotes in acceptance-time order.

### Initial B-tree Approach

A straightforward approach would be to store all quotes in a list and sort them by acceptance time. However, market data arrives continuously, making this approach impractical. In this problem, the maximum delay between acceptance at the exchange and capture is three seconds, which allows us to use a B-tree instead.

I initially stored incoming quotes in a B-tree indexed by acceptance time. Whenever a quote arrived, I used its capture time to output buffered quotes with acceptance times earlier than `capture_time - 3 seconds`, since no subsequent quote can precede them when capture timestamps are chronological. This allows quotes to be reordered while keeping memory usage low. See the [original B-tree reordering implementation](https://github.com/sakupan102/tsuru-parser/blob/e377cbce431d293e391bda811eae4c925ca5cac5/src/main.rs#L38-L57).

### Further Optimization with a Ring Buffer

The B-tree approach incurs the cost of tree traversal and repeated heap allocations as new acceptance timestamps are inserted and expired ones are removed. The three-second reordering window and the centisecond precision of acceptance times provide an opportunity to simplify this data structure.

I therefore replaced the B-tree with a fixed-size ring buffer of 301 buckets. Each bucket contains a `Vec<Payload>`, allowing multiple quotes with the same acceptance time to be stored in arrival order. The bucket index is calculated by taking the acceptance time in epoch centiseconds modulo 301. Two pointers track the logical range of pending timestamps so that quotes can be emitted in acceptance-time order, even when the buffer wraps around.

Once a bucket's quotes have been emitted, its vector is cleared and its allocated capacity is retained for reuse. This reduces the frequency of heap allocations and eliminates the tree lookup cost, at the expense of retaining memory for future quotes. See [`PendingQuotes` in `src/queue.rs`](https://github.com/sakupan102/tsuru-parser/blob/90893a060244d31f828ef473b0324425affd532e/src/queue.rs#L7-L62).

## Resolving Acceptance Dates

Each quote contains an acceptance time in `HHMMSSuu` format so the calendar date must be inferred from the capture timestamp. In most cases, a quote is accepted and captured on the same date in KST. However, a quote accepted at 23:59:59 on one day may be captured at 00:00:01 the following day. Although the supplied PCAP covers only 09:00:00 to 09:00:29 (KST), a general-purpose parser should handle such midnight transitions.

Given the maximum delay of three seconds between acceptance and capture, the parser resolves the date as follows.

- Convert the capture timestamp from UTC to KST and combine its calendar date with the quote's acceptance time.
- If the resulting acceptance timestamp is later than the capture timestamp, subtract one day from the acceptance timestamp.
- Convert the resolved acceptance timestamp back to UTC and represent it as the elapsed time since the Unix epoch.

This preserves chronological ordering across midnight. See [`convert_accepted_time()` in `src/parser.rs`](https://github.com/sakupan102/tsuru-parser/blob/90893a060244d31f828ef473b0324425affd532e/src/parser.rs#L109-L121).

## Optimization

A market data parser must process incoming packets and deliver the resulting data to downstream systems with low latency so that they can respond quickly to market changes. This workload reads packets from a PCAP file and writes quotes to standard output. In a live system, packet reception and downstream delivery would use different mechanisms. Although file I/O and output formatting contribute substantially to the overall execution time, I focused the optimization on market data parsing and quote reordering, which are central to both workloads.

### Fixed-layout IPv4/UDP Fast Path

Analysis of the supplied PCAP yielded the following packet counts.

| Packet type | Count |
|---|---:|
| Total packets | 21,273 |
| Untagged IPv4/UDP packets without IPv4 options | 21,247 |
| Valid quotes | 16,004 |

Nearly all packets in the capture use untagged Ethernet, IPv4 without options, and UDP. In this case, the Ethernet, IPv4, and UDP headers have fixed lengths, allowing the parser to extract the UDP payload directly at a known offset.

I introduced a specialized fast path that checks the expected header layout, packet lengths, fragmentation flags, and destination port before extracting the payload. Packets that do not satisfy these checks fall back to the general-purpose parser provided by `etherparse`. All 16,004 valid quotes in the supplied capture satisfy the fast-path checks. See the [IPv4/UDP payload extraction in `src/capture.rs`](https://github.com/sakupan102/tsuru-parser/blob/90893a060244d31f828ef473b0324425affd532e/src/capture.rs#L13-L43).

To measure the effect of this optimization, I compared commits `66b180e` and `222b692` in release mode. After five warm-up executions, I ran each revision 100 times in randomized order, with standard output redirected to `/dev/null`. For each execution, I summed the measured time spent extracting and parsing all 16,004 valid quotes. The following table reports percentiles of these per-execution totals in normal mode.

| Percentile | Before | After | Reduction |
|---|---:|---:|---:|
| p50 | 736.7 µs | 471.3 µs | 36.0% |
| p90 | 755.2 µs | 486.0 µs | 35.6% |
| p95 | 763.0 µs | 497.8 µs | 34.8% |
| p99 | 780.2 µs | 507.4 µs | 35.0% |

The fast path reduced the measured total parsing time by approximately 35% across these percentiles. Summing the measurements for an entire capture also reduces the relative effect of the timer's limited resolution.

### Cold Path Annotation (No Consistent Performance Improvement)

Starting with Rust 1.95, [`std::hint::cold_path()`](https://doc.rust-lang.org/std/hint/fn.cold_path.html) can be used to mark a code path as unlikely to execute, allowing the compiler to optimize the common path. I experimented with this hint to see whether it could improve branch prediction and reduce parsing latency.

As discussed above, the acceptance and capture dates are usually the same, and adjusting the acceptance date to the previous day is rarely necessary. This made the date adjustment a natural candidate for a cold path.
Although the hint changed the generated machine code, the benchmarks showed no consistent improvement in parsing time. One possible explanation is that the CPU's dynamic branch predictor already handles this highly predictable branch well.

## Benchmark Environment

| Component | Specification |
|---|---|
| Machine | MacBook Air (Mac16,12) |
| Processor | Apple M4, 10 CPU cores (4 performance, 6 efficiency) |
| Memory | 24 GB unified memory |
| Operating system | macOS 26.7.3 |
| Rust compiler | rustc 1.96.0 (LLVM 22.1.2) |
| Target | `aarch64-apple-darwin` |
| Build profile | Release |

## Use of AI
As of December 21, 2026, AI tools have become capable enough to produce a complete solution to an assignment in very little time. I wanted to work through the assignment myself, so I developed the initial implementation and made the core design decisions. I used AI primarily as a research tool to look up technical information, with additional assistance in benchmark methodology and measurements and translation of the documentation.
