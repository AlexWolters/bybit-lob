use crate::types::{Level, Price, Qty};
use serde_json::Value;

pub const PRICE_PRECISION: u32 = 4;
pub const QTY_PRECISION: u32 = 5;

pub fn extract_book_data(data: &Value) -> (Vec<Level>, Vec<Level>) {
    let mut bids: Vec<Level> = Vec::new();
    let mut asks: Vec<Level> = Vec::new();
    append_levels(data.get("b"), &mut bids);
    append_levels(data.get("a"), &mut asks);
    (bids, asks)
}

fn append_levels(data: Option<&Value>, bids_asks: &mut Vec<Level>) {
    let Some(inside_data) = data else {
        return;
    };
    let Some(rows) = inside_data.as_array() else {
        return;
    };
    for row in rows {
        let Value::Array(pair) = row else {
            continue;
        };
        if pair.len() != 2 {
            continue;
        }
        let Some(price_str) = pair[0].as_str() else {
            continue;
        };
        let Some(qty_str) = pair[1].as_str() else {
            continue;
        };
        let Some(price_ticks) = parse_decimal_to_ticks(price_str, PRICE_PRECISION) else {
            continue;
        };
        let Some(qty_ticks) = parse_decimal_to_ticks(qty_str, QTY_PRECISION) else {
            continue;
        };
        bids_asks.push(Level {
            price: Price(price_ticks),
            qty: Qty(qty_ticks),
        });
    }
}

fn parse_decimal_to_ticks(s: &str, precision: u32) -> Option<i64> {
    let scale_digits: usize = precision as usize;
    let scale = 10_i64.pow(precision);

    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    let whole_i: i64 = whole.parse().ok()?;

    let frac_len = frac.len().min(scale_digits);
    let frac_part = &frac[..frac_len];

    let mut frac_i: i64 = if frac_part.is_empty() {
        0
    } else {
        frac_part.parse().ok()?
    };

    let padding = scale_digits - frac_len;
    frac_i *= 10_i64.pow(padding as u32);

    Some(whole_i * scale + frac_i)
}

/// Format fixed-point price ticks as a decimal string (e.g. ETHUSDT USDT).
pub fn format_price_ticks(ticks: i64) -> String {
    format_scaled(ticks, PRICE_PRECISION)
}

/// Format fixed-point quantity ticks as a decimal string (e.g. ETH base).
pub fn format_qty_ticks(ticks: i64) -> String {
    format_scaled(ticks, QTY_PRECISION)
}

fn format_scaled(ticks: i64, precision: u32) -> String {
    let scale = 10_i64.pow(precision);
    let whole = ticks / scale;
    let frac = (ticks % scale).abs();
    format!("{}.{:0width$}", whole, frac, width = precision as usize)
}

/// Sub-1 bp spreads: milli-bps (1 unit = 0.001 bp).
pub fn spread_milli_bps(spread_ticks: i64, mid_ticks: i64) -> Option<i64> {
    if mid_ticks <= 0 {
        return None;
    }
    Some((i128::from(spread_ticks) * 10_000_000 / i128::from(mid_ticks)) as i64)
}

pub fn format_spread_milli_bps(milli_bps: i64) -> String {
    let whole = milli_bps / 1000;
    let frac = milli_bps % 1000;
    if whole == 0 {
        format!("0.{:03} bps", frac)
    } else {
        format!("{}.{:03} bps", whole, frac)
    }
}