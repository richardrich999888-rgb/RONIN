# AVEG Build Instructions

## Prerequisites

### macOS
```bash
# Install Xcode Command Line Tools (required for C compiler)
xcode-select --install

# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup install nightly
rustup default nightly
```

### Linux (Ubuntu/Debian)
```bash
# Install build essentials
sudo apt-get update
sudo apt-get install build-essential pkg-config

# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup install nightly
rustup default nightly
```

## Building AVEG

```bash
cd aveg-core

# Build all components
cargo build --release

# Run the daemon
cargo run --release --bin aveg-daemon

# Run the benchmark
cargo run --release --example benchmark
```

## Expected Benchmark Results

The benchmark should complete 1,000,000 operations in:
- **Target:** < 100ms
- **Stretch Goal:** < 10ms

Example output:
```
>>> BENCHMARK: Write Performance
..........
>>> RESULTS
  Iterations:  1000000
  Duration:    8.5ms
  Throughput:  117.65 Million Ops/Sec
  Avg Latency: 8.50 ns/op

✓ PASS: Target < 100ms achieved
✓ EXCELLENT: Stretch goal < 10ms achieved!
```

## Platform Notes

- **Linux 5.10+**: Full support (io_uring reactor)
- **macOS**: Arena works, reactor is limited (no io_uring)
- **Windows**: Not currently supported

## Troubleshooting

### "xcode-select: note: No developer tools were found"
Run: `xcode-select --install`

### "linking with `cc` failed"
Ensure Xcode Command Line Tools are installed

### "io_uring not found"
This is expected on macOS. The arena will still work, but the reactor will be limited.
