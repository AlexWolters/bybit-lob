#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Bid,
    Ask,
}

/// Fixed-point price in ticks (scale documented when parsing Bybit strings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Price(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Qty(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub price: Price,
    pub qty: Qty,
}

/// Cached top-of-book metrics, refreshed on each snapshot/delta apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopOfBook {
    pub bid: Level,
    pub ask: Level,
    pub mid_ticks: i64,
    /// Size-weighted fair price at the touch: (ask×bid_qty + bid×ask_qty) / (bid_qty + ask_qty).
    pub microprice_ticks: i64,
    pub spread_ticks: i64,
    pub spread_bps: i64,
}