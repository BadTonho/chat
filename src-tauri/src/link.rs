use url::Url;

/// Converte o link colado em uma URL de WebSocket.
/// - `https://site/c/TOKEN` -> `wss://site/c/TOKEN/ws`
/// - `wss://...` é usado como está
/// - `ws://` / `http://` são aceitos para qualquer host (uso pessoal, sem HTTPS)
pub fn to_ws_url(input: &str) -> Result<String, String> {
    let mut url = Url::parse(input.trim()).map_err(|_| "Link inválido".to_string())?;
    url.host_str().ok_or("Link sem host")?;

    match url.scheme() {
        "wss" => return Ok(url.to_string()),
        "ws" => return Ok(url.to_string()),
        "https" => {}
        "http" => {}
        _ => return Err("Use um link https://".into()),
    }

    let secure = url.scheme() == "https";
    let path = url.path().trim_end_matches('/').to_string();
    if !path.ends_with("/ws") {
        url.set_path(&format!("{path}/ws"));
    }
    let s = url.to_string();
    let rest = s.split_once("://").map(|x| x.1).unwrap_or("");
    Ok(format!("{}://{}", if secure { "wss" } else { "ws" }, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_vira_wss() {
        assert_eq!(
            to_ws_url("https://site.com/c/abc").unwrap(),
            "wss://site.com/c/abc/ws"
        );
        assert_eq!(
            to_ws_url(" https://site.com/c/abc/ ").unwrap(),
            "wss://site.com/c/abc/ws"
        );
    }

    #[test]
    fn mantem_query() {
        assert_eq!(
            to_ws_url("https://site.com/c/abc?k=1").unwrap(),
            "wss://site.com/c/abc/ws?k=1"
        );
    }

    #[test]
    fn wss_direto_e_local() {
        assert_eq!(to_ws_url("wss://a.com/x").unwrap(), "wss://a.com/x");
        assert_eq!(to_ws_url("ws://localhost:9000/").unwrap(), "ws://localhost:9000/");
        assert_eq!(to_ws_url("http://127.0.0.1:9000/c/t").unwrap(), "ws://127.0.0.1:9000/c/t/ws");
    }

    #[test]
    fn ws_http_qualquer_host() {
        assert_eq!(
            to_ws_url("ws://example.com:3001/ws?token=x").unwrap(),
            "ws://example.com:3001/ws?token=x"
        );
    }

    #[test]
    fn rejeita_invalido() {
        assert_eq!(to_ws_url("http://site.com/c/abc").unwrap(), "ws://site.com/c/abc/ws");
        assert_eq!(to_ws_url("ws://site.com/x").unwrap(), "ws://site.com/x");
        assert!(to_ws_url("javascript:alert(1)").is_err());
        assert!(to_ws_url("lixo").is_err());
    }
}
