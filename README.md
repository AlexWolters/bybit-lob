# bybit-lob

Live **Level-2 order book** reconstructor for **Bybit Spot** `orderbook.50.ETHUSDT`: WebSocket snapshot + delta feed into an in-memory book, with cached top-of-book metrics for a reader task.

Rust practice project (LOB mechanics, async, fixed-point market data). Not trading advice; no orders are placed.

## Features

- Subscribe to Bybit public spot WebSocket (`wss://stream.bybit.com/v5/public/spot`)
- Apply **snapshot** and **delta** messages into a local `OrderBook` (depth 50 per side on the wire)
- **`TopOfBook`** refreshed on every apply: BBO, mid, microprice, spread (ticks + bps)
- **Writer / reader split**: one task ingests WS updates under `write()`; another polls `TopOfBook` under `read()`
- Unit tests for book logic and microprice behavior

## Requirements

- [Rust](https://rustup.rs/) (edition 2024 toolchain)
- Network access to Bybit (TLS via `native-tls` on Windows)

## Run

```bash
cargo test
cargo run
```

After subscribe ack, the reader prints lines like:

```text
3.18922 @ 1473.2800 | 1.77151 @ 1473.2900 | mid 1473.2850 micro 1473.2864 spread 0.0100 USDT (0.067 bps)
```

Bid/ask quantities are **ETH**; prices and spread are **USDT** (formatted from internal ticks).

## Architecture

```text
Bybit WS  -->  main loop (writer)  -->  Arc<RwLock<OrderBook>>
                                              |
                    apply_snapshot / apply_delta + recompute_top()
                                              |
                    spawned task (reader)  -->  read lock --> TopOfBook snapshot --> println
```

| Module   | Role |
|----------|------|
| `bybit`  | Parse JSON levels; decimal strings → fixed-point ticks |
| `book`   | `BTreeMap` bids/asks; snapshot/delta; cached `TopOfBook` |
| `types`  | `Price`, `Qty`, `Level`, `TopOfBook` |
| `main`   | WebSocket client + tokio tasks |

## Fixed-point `i64` (why not `f64` on the hot path)

Wire prices and sizes arrive as **decimal strings**. The book stores them as **integer ticks** in `i64` wrappers (`Price`, `Qty`):

| Field | Scale | Example |
|-------|--------|---------|
| Price | 10⁴ (4 dp) | `1473.28` → `14_732_800` |
| Qty   | 10⁵ (5 dp) | `3.18922` ETH → tick count |

**Rationale:**

- **Determinism** — no binary floating-point surprises in comparisons, spreads, or map keys
- **Performance** — integer ops on `i64` are cheap; `BTreeMap` keys are plain integers
- **Latency-friendly style** — aligns with how many execution / LOB systems represent ticks internally

Derived metrics (`mid`, `spread`, `spread_bps`, **microprice**) are computed in tick space. **Microprice** uses `i128` for `price × qty` intermediates to avoid `i64` overflow, then divides back to price ticks.

Display formatting (USDT / ETH strings, sub-1 bp spread) happens at the **logging boundary** in `bybit`, not in the core book.

## `TopOfBook` fields

| Field | Meaning |
|-------|---------|
| `bid`, `ask` | Best level (price + size) |
| `mid_ticks` | `(bid + ask) / 2` (integer half-tick truncate when spread is odd) |
| `microprice_ticks` | Size-weighted fair price at the touch |
| `spread_ticks` | Ask − bid in price ticks |
| `spread_bps` | Integer bps (`spread / mid × 10_000`); logs use milli-bps for sub-1 bp |

## Tests

```bash
cargo test
```

Covers empty book, snapshot/delta, depth ordering, `TopOfBook` updates, and microprice skew when touch sizes differ.

## License

See repository settings or add a `LICENSE` file if you publish terms.