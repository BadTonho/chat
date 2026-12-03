# O que o servidor precisa fazer (para o Chat Reader)

O app **não abre a página `/overlay`**. Ele se conecta por **WebSocket** e desenha as mensagens. O servidor só precisa de um endpoint WebSocket que envie JSON.

## 1. Endpoint WebSocket

Exemplo: `ws://seu-servidor:3001/ws?token=SEU_TOKEN` (ou `wss://` se tiver HTTPS). O endereço não fica fixo no app: você cola o link completo.

- Ao conectar, validar o `token` (se for inválido, fechar a conexão).
- Para cada mensagem do chat, enviar **uma mensagem de texto com JSON** a todos os clientes conectados.
- Se o servidor já alimenta a página `/overlay` por WebSocket, **é provável que esse endpoint já exista**. Basta reaproveitar o mesmo formato, ou adaptar para o formato abaixo.

## 2. Formato das mensagens

Mensagem única:
```json
{ "author": "nome", "text": "mensagem", "color": "#ff0000", "platform": "twitch" }
```
- `text` é obrigatório. Mensagens com `text` vazio são ignoradas.
- `author` é opcional (se faltar, aparece `?`). Limite: 64 caracteres.
- `color` é opcional, no formato `#rgb` ou `#rrggbb`. Qualquer outro valor é ignorado.
- `platform` é opcional (`twitch`, `kick`, `youtube`...). Limite: 16 caracteres.
- `text` é cortado em 1000 caracteres. Não envie HTML: o app mostra tudo como texto puro.

Histórico (opcional, enviado uma vez logo após a conexão):
```json
{ "type": "history", "messages": [ { "author": "a", "text": "oi" }, { "author": "b", "text": "ola" } ] }
```
O app mostra no máximo as últimas 300 mensagens do histórico.

## 3. Exemplo (Node.js com a biblioteca `ws`)

```js
import { WebSocketServer } from "ws";

const wss = new WebSocketServer({ noServer: true });

// no seu servidor HTTP existente:
server.on("upgrade", (req, socket, head) => {
  const url = new URL(req.url, "http://x");
  if (url.pathname !== "/ws" || url.searchParams.get("token") !== process.env.CHAT_TOKEN) {
    socket.destroy();
    return;
  }
  wss.handleUpgrade(req, socket, head, (ws) => wss.emit("connection", ws));
});

// chame isto sempre que chegar uma mensagem do chat:
export function broadcast(msg) {
  const data = JSON.stringify(msg); // { author, text, color?, platform? }
  for (const c of wss.clients) if (c.readyState === 1) c.send(data);
}
```

## 4. Segurança

- **Use token** no link se o chat for privado. Use valores fictícios na documentação e em exemplos versionados.
- **Prefira `wss://` (HTTPS).** Sem isso, o tráfego vai sem criptografia, incluindo o token. Dá para fazer com Nginx ou Caddy na frente, com um domínio e Let's Encrypt.
- O app também aceita `ws://` e `http://`. Use esses esquemas para testes locais ou em redes de confiança.

## 5. O link que você cola no app

- `wss://seudominio.com/ws?token=SEU_TOKEN`, que é usado como está.
- Ou `https://seudominio.com/c/SEU_TOKEN`, que o app converte para `wss://seudominio.com/c/SEU_TOKEN/ws`. Nesse caso o servidor precisa atender esse caminho.

## 6. Como testar

1. Rode o servidor e envie uma mensagem de teste pelo `broadcast`.
2. Cole o link no app e confira a bolinha de status: verde = conectado, amarela = conectando, vermelha = desconectado.
3. Para testar sem o seu servidor, rode `node test-server.mjs` e cole `ws://127.0.0.1:9000/c/teste/ws`.
