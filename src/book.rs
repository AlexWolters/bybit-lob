use std::collections::BTreeMap;

use crate::types::{Level, Price, Qty, Side, TopOfBook};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OrderBook {
    bids: BTreeMap<Price, Qty>,
    asks: BTreeMap<Price, Qty>,
    top: Option<TopOfBook>,
}

impl OrderBook {
    pub fn new() -> Self {
        Self::default()
    }

    //init function
    pub fn apply_snapshot(&mut self, bids: &[Level], asks: &[Level]) {
        self.bids.clear();
        self.asks.clear();
        Self::apply_levels(&mut self.bids, bids);
        Self::apply_levels(&mut self.asks, asks);
        self.recompute_top();
    }

    pub fn apply_delta(&mut self, bids: &[Level], asks: &[Level]) {
        Self::apply_levels(&mut self.bids, bids);
        Self::apply_levels(&mut self.asks, asks);
        self.recompute_top();
    }

    pub fn top(&self) -> Option<&TopOfBook> {
        self.top.as_ref()
    }

    pub fn top_snapshot(&self) -> Option<TopOfBook> {
        self.top
    }

    fn recompute_top(&mut self) {
        let Some(bid) = self.best_bid() else {
            self.top = None;
            return;
        };
        let Some(ask) = self.best_ask() else {
            self.top = None;
            return;
        };
        if ask.price.0 <= bid.price.0 {
            self.top = None;
            return;
        }

        let mid_ticks = (bid.price.0 + ask.price.0) / 2;
        let spread_ticks = ask.price.0 - bid.price.0;
        let spread_bps = spread_ticks * 10_000 / mid_ticks;
        let Some(microprice_ticks) = Self::microprice_ticks(bid, ask) else {
            self.top = None;
            return;
        };

        self.top = Some(TopOfBook {
            bid,
            ask,
            mid_ticks,
            microprice_ticks,
            spread_ticks,
            spread_bps,
        });
    }

    /// Touch microprice in ticks; None if both touch sizes are zero.
    fn microprice_ticks(bid: Level, ask: Level) -> Option<i64> {
        let qb = i128::from(bid.qty.0);
        let qa = i128::from(ask.qty.0);
        let denom = qb + qa;
        if denom == 0 {
            return None;
        }
        let pb = i128::from(bid.price.0);
        let pa = i128::from(ask.price.0);
        let num = pa * qb + pb * qa;
        Some((num / denom) as i64)
    }

    /// Mid price in ticks from cached top; `None` if no valid BBO.
    pub fn mid_ticks(&self) -> Option<i64> {
        self.top().map(|t| t.mid_ticks)
    }

    pub fn best_bid(&self) -> Option<Level> {
        let maybe_entry = self.bids.iter().next_back();
        match maybe_entry {
            None => None,
            Some(entry) => Some(Self::level_from_entry(entry)),
        }
    }

    pub fn best_ask(&self) -> Option<Level> {
        let maybe_entry = self.asks.iter().next();
        match maybe_entry {
            None => None,
            Some(entry) => Some(Self::level_from_entry(entry)),
        }
    }

    /// Spread in price ticks: best_ask - best_bid. None if either side is empty or crossed.
    pub fn spread_ticks(&self) -> Option<i64> {
        let bid = self.best_bid()?;
        let ask = self.best_ask()?;
        if ask.price.0 > bid.price.0 {
            Some(ask.price.0 - bid.price.0)
        } else {
            None
        }
    }

    pub fn depth(&self, side: Side, n: usize) -> Vec<Level> {
        let mut levels = Vec::new();
        match side {
            Side::Bid => {
                for entry in self.bids.iter().rev().take(n) {
                    levels.push(Self::level_from_entry(entry));
                }
            }
            Side::Ask => {
                for entry in self.asks.iter().take(n) {
                    levels.push(Self::level_from_entry(entry));
                }
            }
        }
        levels
    }

    fn level_from_entry(entry: (&Price, &Qty)) -> Level {
        let (&price, &qty) = entry;
        Level { price, qty }
    }

    fn apply_levels(map: &mut BTreeMap<Price, Qty>, levels: &[Level]) {
        for level in levels {
            if level.qty == Qty(0) {
                map.remove(&level.price);
            } else {
                map.insert(level.price, level.qty);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Level, Price, Qty};

    fn lvl(price: i64, qty: i64) -> Level {
        Level {
            price: Price(price),
            qty: Qty(qty),
        }
    }

    #[test]
    fn empty_book_has_no_bbo() {
        let book = OrderBook::new();
        assert!(book.best_bid().is_none());
        assert!(book.best_ask().is_none());
        assert!(book.spread_ticks().is_none());
        assert!(book.top().is_none());
    }

    #[test]
    fn snapshot_sets_bbo() {
        let mut book = OrderBook::new();
        book.apply_snapshot(
            &[lvl(100, 5), lvl(99, 1)],
            &[lvl(110, 3), lvl(111, 2)],
        );
        assert_eq!(book.best_bid().unwrap(), lvl(100, 5));
        assert_eq!(book.best_ask().unwrap(), lvl(110, 3));
        assert_eq!(book.spread_ticks(), Some(10));
        let top = book.top().unwrap();
        assert_eq!(top.bid, lvl(100, 5));
        assert_eq!(top.ask, lvl(110, 3));
        assert_eq!(top.mid_ticks, 105);
        assert_eq!(top.spread_ticks, 10);
        assert_eq!(top.spread_bps, 10 * 10_000 / 105);
        assert_eq!(top.microprice_ticks, (110 * 5 + 100 * 3) / 8);
    }

    #[test]
    fn microprice_skews_toward_thin_side() {
        let mut book = OrderBook::new();
        book.apply_snapshot(&[lvl(100, 9)], &[lvl(110, 1)]);
        let top = book.top().unwrap();
        assert_eq!(top.mid_ticks, 105);
        assert_eq!(top.microprice_ticks, 109);
        book.apply_snapshot(&[lvl(100, 1)], &[lvl(110, 9)]);
        let top = book.top().unwrap();
        assert_eq!(top.microprice_ticks, 101);
    }

    #[test]
    fn microprice_equals_mid_when_touch_sizes_equal() {
        let mut book = OrderBook::new();
        book.apply_snapshot(&[lvl(100, 5)], &[lvl(110, 5)]);
        let top = book.top().unwrap();
        assert_eq!(top.mid_ticks, top.microprice_ticks);
    }

    #[test]
    fn delta_updates_top() {
        let mut book = OrderBook::new();
        book.apply_snapshot(&[lvl(100, 1)], &[lvl(110, 1)]);
        book.apply_delta(&[lvl(101, 2)], &[lvl(109, 3)]);
        let top = book.top().unwrap();
        assert_eq!(top.bid, lvl(101, 2));
        assert_eq!(top.ask, lvl(109, 3));
        assert_eq!(top.mid_ticks, (101 + 109) / 2);
        assert_eq!(top.spread_ticks, 8);
    }

    #[test]
    fn delta_upserts_and_deletes() {
        let mut book = OrderBook::new();
        book.apply_snapshot(&[lvl(100, 5)], &[lvl(110, 1)]);
        book.apply_delta(&[lvl(100, 8), lvl(99, 0)], &[]);
        assert_eq!(book.best_bid().unwrap(), lvl(100, 8));
        book.apply_delta(&[lvl(100, 0)], &[]);
        assert!(book.best_bid().is_none());
        assert!(book.top().is_none());
    }

    #[test]
    fn snapshot_replaces_prior_state() {
        let mut book = OrderBook::new();
        book.apply_snapshot(&[lvl(100, 5), lvl(90, 1)], &[lvl(110, 1)]);
        book.apply_snapshot(&[lvl(50, 1)], &[lvl(60, 1)]);
        assert_eq!(book.best_bid().unwrap(), lvl(50, 1));
        assert_eq!(book.best_ask().unwrap(), lvl(60, 1));
        assert_eq!(book.depth(Side::Bid, 10), vec![lvl(50, 1)]);
    }

    #[test]
    fn delete_missing_level_is_noop() {
        let mut book = OrderBook::new();
        book.apply_snapshot(&[lvl(100, 1)], &[lvl(110, 1)]);
        book.apply_delta(&[lvl(42, 0)], &[]);
        assert_eq!(book.best_bid().unwrap(), lvl(100, 1));
    }

    #[test]
    fn depth_returns_sorted_levels() {
        let mut book = OrderBook::new();
        book.apply_snapshot(
            &[lvl(100, 1), lvl(99, 2), lvl(98, 3)],
            &[lvl(101, 1), lvl(102, 2)],
        );
        assert_eq!(
            book.depth(Side::Bid, 2),
            vec![lvl(100, 1), lvl(99, 2)]
        );
        assert_eq!(book.depth(Side::Ask, 2), vec![lvl(101, 1), lvl(102, 2)]);
    }
}