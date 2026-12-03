use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::{
    net::TcpStream,
    time::{Instant, MissedTickBehavior, interval_at, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const MAX_AUTHOR: usize = 64;
const MAX_TEXT: usize = 1000;
const MAX_HISTORY: usize = 2000; // teto; o front corta no limite escolhido pelo usuário
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(10);
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChatMsg {
    pub author: String,
    pub text: String,
    pub color: Option<String>,
    pub platform: Option<String>,
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Aceita só cores no formato #rgb ou #rrggbb.
fn valid_color(s: &str) -> Option<String> {
    let h = s.strip_prefix('#')?;
    if (h.len() == 3 || h.len() == 6) && h.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(s.to_string())
    } else {
        None
    }
}

fn parse_one(v: &Value) -> Option<ChatMsg> {
    let text = v.get("text")?.as_str()?;
    if text.is_empty() {
        return None;
    }
    let author = v.get("author").and_then(Value::as_str).unwrap_or("?");
    Some(ChatMsg {
        author: clip(author, MAX_AUTHOR),
        text: clip(text, MAX_TEXT),
        color: v.get("color").and_then(Value::as_str).and_then(valid_color),
        platform: v
            .get("platform")
            .and_then(Value::as_str)
            .map(|p| clip(p, 16)),
    })
}

/// Aceita uma mensagem única ou `{"type":"history","messages":[...]}`.
pub fn parse_payload(raw: &str) -> Vec<ChatMsg> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return vec![];
    };
    if v.get("type").and_then(Value::as_str) == Some("history") {
        let Some(arr) = v.get("messages").and_then(Value::as_array) else {
            return vec![];
        };
        let start = arr.len().saturating_sub(MAX_HISTORY);
        return arr[start..].iter().filter_map(parse_one).collect();
    }
    parse_one(&v).into_iter().collect()
}

fn status(app: &AppHandle, s: &str) {
    let _ = app.emit("chat-status", s);
}

async fn read_chat(
    mut stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    heartbeat_interval: Duration,
    mut on_messages: impl FnMut(Vec<ChatMsg>),
) {
    let mut heartbeat = interval_at(Instant::now() + heartbeat_interval, heartbeat_interval);
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut awaiting_pong = false;

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if awaiting_pong {
                    break;
                }
                let ping = stream.send(Message::Ping(Default::default()));
                if !matches!(timeout(heartbeat_interval, ping).await, Ok(Ok(()))) {
                    break;
                }
                awaiting_pong = true;
            }
            message = stream.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    let messages = parse_payload(text.as_str());
                    if !messages.is_empty() {
                        on_messages(messages);
                    }
                }
                Some(Ok(Message::Pong(payload))) if payload.is_empty() => awaiting_pong = false,
                Some(Ok(Message::Close(_))) => {
                    let _ = timeout(heartbeat_interval, stream.flush()).await;
                    break;
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => break,
            }
        }
    }
}

/// Conecta e reconecta com espera crescente, até a task ser abortada.
pub async fn run(app: AppHandle, url: String) {
    let mut delay = 1u64;
    loop {
        status(&app, "connecting");
        let connection = timeout(CONNECTION_TIMEOUT, connect_async(url.as_str())).await;
        if let Ok(Ok((stream, _))) = connection {
            status(&app, "connected");
            delay = 1;
            read_chat(stream, HEARTBEAT_INTERVAL, |messages| {
                let _ = app.emit("chat-messages", messages);
            })
            .await;
        }
        status(&app, "disconnected");
        tokio::time::sleep(Duration::from_secs(delay)).await;
        delay = (delay * 2).min(30);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;

    #[tokio::test]
    async fn detecta_conexao_aberta_sem_resposta() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (client, server) = tokio::join!(connect_async(url), async {
            let (socket, _) = listener.accept().await.unwrap();
            accept_async(socket).await.unwrap()
        });
        let (client, _) = client.unwrap();

        // Mantém a conexão aberta sem ler o Ping nem enviar um Pong.
        timeout(
            Duration::from_secs(2),
            read_chat(client, Duration::from_millis(50), |_| {}),
        )
        .await
        .expect("o cliente deve detectar a falta de Pong");
        drop(server);
    }

    #[test]
    fn mensagem_simples() {
        let m = parse_payload(r##"{"author":"ana","text":"oi","color":"#ff0000","platform":"twitch"}"##);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].author, "ana");
        assert_eq!(m[0].color.as_deref(), Some("#ff0000"));
    }

    #[test]
    fn cor_invalida_ignorada() {
        let m = parse_payload(r#"{"author":"a","text":"x","color":"red;background:url(x)"}"#);
        assert_eq!(m[0].color, None);
    }

    #[test]
    fn historico() {
        let m = parse_payload(r#"{"type":"history","messages":[{"author":"a","text":"1"},{"text":"2"},{"author":"c"}]}"#);
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].author, "?");
    }

    #[test]
    fn lixo_e_limites() {
        assert!(parse_payload("nao é json").is_empty());
        assert!(parse_payload(r#"{"text":""}"#).is_empty());
        let longo = "x".repeat(5000);
        let m = parse_payload(&format!(r#"{{"text":"{longo}"}}"#));
        assert_eq!(m[0].text.chars().count(), MAX_TEXT);
    }
}
