// Servidor de teste: node test-server.mjs  ->  cole ws://127.0.0.1:9000/c/teste/ws no app
// Usa o módulo 'ws' (npm install --no-save --package-lock=false ws)
import { WebSocketServer } from "ws";

const wss = new WebSocketServer({ host: "127.0.0.1", port: 9000 });
const nomes = ["ana", "bruno", "carla", "<b>hack</b>"];
const cores = ["#ff4444", "#44aaff", "#44dd88", "#ffaa00"];
let n = 0;

wss.on("connection", (ws) => {
  console.log("cliente conectado");
  ws.send(JSON.stringify({ type: "history", messages: [{ author: "sistema", text: "histórico carregado" }] }));
  const t = setInterval(() => {
    const i = n++ % nomes.length;
    ws.send(JSON.stringify({ author: nomes[i], text: `mensagem de teste #${n}`, color: cores[i], platform: "twitch" }));
  }, 700);
  ws.on("close", () => clearInterval(t));
});
wss.on("listening", () => console.log("ouvindo em ws://127.0.0.1:9000"));
