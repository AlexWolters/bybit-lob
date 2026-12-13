use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use LOB::{
    OrderBook,
    bybit::{
        extract_book_data, format_price_ticks, format_qty_ticks, format_spread_milli_bps,
        spread_milli_bps,
    },
};
use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::Duration;

#[tokio::main]
async fn main() {
    let url = "wss://stream.bybit.com/v5/public/spot";
    let (mut ws, _) = connect_async(url).await.expect("Connection Error: ");
    let book = Arc::new(RwLock::new(OrderBook::new()));
    let subscribe = r#"{"op":"subscribe","args":["orderbook.50.ETHUSDT"]}"#;
    ws.send(Message::Text(subscribe.into()))
        .await
        .expect("send subscribe");
    let book_reader = Arc::clone(&book);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let snapshot = {
                let book = book_reader.read().await;
                book.top_snapshot()
            };
            if let Some(t) = snapshot {
                let spread_bps = spread_milli_bps(t.spread_ticks, t.mid_ticks)
                    .map(format_spread_milli_bps)
                    .unwrap_or_else(|| "?".to_string());
                println!(
                    "{} @ {} | {} @ {} | mid {} micro {} spread {} USDT ({})",
                    format_qty_ticks(t.bid.qty.0),
                    format_price_ticks(t.bid.price.0),
                    format_qty_ticks(t.ask.qty.0),
                    format_price_ticks(t.ask.price.0),
                    format_price_ticks(t.mid_ticks),
                    format_price_ticks(t.microprice_ticks),
                    format_price_ticks(t.spread_ticks),
                    spread_bps,
                );
            }
        }
    });

    loop {
        let msg = ws.next().await;
        let msg = match msg {
            None => {
                println!("stream ended");
                break;
            }
            Some(Err(e)) => {
                eprintln!("websocket error: {e}");
                break;
            }
            Some(Ok(m)) => m,
        };


  match msg {
            Message::Text(text) => {
                let value: serde_json::Value = match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("bad json: {e}");
                        continue;
                    }
                };

                if value.get("success").and_then(|v| v.as_bool()) == Some(true) {
                    println!("[ack] subscribe ok");
                    continue;
                }
                match value.get("type").and_then(|v| v.as_str()) {
                    Some("snapshot") => {
                        let data = &value["data"];
                        let (bids, asks) = extract_book_data(data);
                        let mut guard = book.write().await;
                        guard.apply_snapshot(&bids, &asks);
                    }
                    Some("delta") => {
                        let data = &value["data"];
                        let (bids, asks) = extract_book_data(data);
                        let mut guard = book.write().await;
                        guard.apply_delta(&bids, &asks);
                    }
                    Some(other) => {
                        println!("[unknown type] {other}");
                    } 
                    None => {
                        println!("[no type] {}", &text[..text.len().min(120)]);
                    }
}

            }
            other => {
                println!("non-text frame: {other:?}");
            }
        }
    }
}