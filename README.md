# Chat Reader

App desktop para acompanhar mensagens de chat recebidas de um servidor WebSocket. Tem reconexão automática, modo Overlay com janela sempre no topo, fonte e tamanho ajustáveis, controle de opacidade e limite de mensagens na tela.

## Como usar

1. No Windows, instale o app pelo `*-setup.exe` de um release publicado ou pelo instalador gerado pelo CI para teste.
2. Abra o Chat Reader, clique na engrenagem e cole o endereço WebSocket do seu servidor. Use `wss://` para conexões remotas.
3. Clique em **Conectar**. Use o painel para ajustar o visual ou ativar o **Overlay**. Pressione **Esc** para sair do Overlay.

Para integrar seu próprio servidor, veja o [formato das mensagens e exemplos de endpoint](SERVIDOR.md).

## Desenvolvimento no Windows

Instale o Node.js 24, Rust estável com o target MSVC, Microsoft C++ Build Tools e WebView2. Veja os [pré-requisitos do Tauri](https://v2.tauri.app/start/prerequisites/).

```powershell
npm ci
npm run tauri -- dev
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Em outro terminal, inicie o servidor de mensagens fictícias.

```powershell
npm install --no-save --package-lock=false ws
node test-server.mjs
```

No app, conecte a `ws://127.0.0.1:9000/c/teste/ws`.

## CI manual e releases

Com os dois workflows na branch padrão, abra **Actions**, escolha o workflow e clique em **Run workflow**. Selecione a branch que quer compilar. [Documentação do GitHub Actions](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow).

- [**CI Windows**](.github/workflows/windows.yml) roda os testes e disponibiliza o instalador Windows x64 em **Artifacts**, com o nome `chat-reader-windows-x64`.
- [**Release Windows em rascunho**](.github/workflows/release-draft.yml) roda os mesmos testes, gera um instalador com atualização automática habilitada e o anexa a um rascunho em **Releases**. A tag vem de `src-tauri/tauri.conf.json`, por exemplo `v0.1.0`. A automação para se essa tag ou um release da mesma versão já existir. Revise o instalador e as notas antes de publicar manualmente.

## Atualização automática

Os instaladores gerados pelo workflow **Release Windows em rascunho** incluem o endereço do repositório automaticamente. Depois que o repositório estiver público, o app consulta o último release estável toda vez que abre. Se encontrar uma versão mais nova, baixa o instalador em segundo plano e confere o tamanho e o SHA-256 informado pelo GitHub. Na próxima abertura, com acesso ao GitHub, o app confere o instalador baixado de novo e instala a atualização. O Windows reabre o app ao concluir. [API de releases do GitHub](https://docs.github.com/en/rest/releases/releases#get-the-latest-release).

Na engrenagem de configurações, **Verificar atualizações** consulta o GitHub e baixa a versão disponível. Quando o instalador estiver pronto, **Atualizar agora** inicia a instalação sem esperar pela próxima abertura.

Para distribuir a atualização, aumente a versão em `src-tauri/tauri.conf.json`, gere um novo rascunho e publique-o como o release mais recente depois de revisar. O instalador usa o SHA-256 do GitHub sem assinatura digital. Quem instalou uma versão anterior sem o atualizador precisa instalar manualmente a primeira versão gerada pelo workflow de release. Builds locais e execuções manuais do **CI Windows** deixam a busca por atualizações desativada.

## Antes de tornar o repositório público

- Use endereços fictícios nos exemplos e mantenha links privados, tokens, chaves e capturas reais de chat fora do repositório. O link colado e as preferências ficam no armazenamento local do app.
- Revise `git status --short` e `git diff --cached` antes de enviar alterações. Revise também o histórico das branches e tags que serão públicas com um scanner de segredos, por exemplo `gitleaks git --redact .`. O `.gitignore` só impede novas inclusões de arquivos ignorados.
- Revise também o que já existe no GitHub, incluindo Actions, artefatos, releases, issues e pull requests. Se uma credencial já apareceu no histórico ou em um artefato, revogue ou rotacione a credencial e remova a exposição antes de mudar a visibilidade.
