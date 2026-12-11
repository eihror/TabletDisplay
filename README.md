# TabletDisplay

Use um tablet Android como monitor espelhado ou estendido no **Linux com Hyprland**, por um cabo USB. O TabletDisplay cria e gerencia a saída virtual, executa o WayVNC em `127.0.0.1` e abre um túnel `adb reverse` para o [AVNC](https://github.com/gujjwal00/avnc) no tablet. O fluxo normal é feito pela interface gráfica, sem Wi-Fi, internet, ancoragem USB, Sunshine, Moonlight ou scrcpy.

> **Estado: versão Linux 0.1.0 em validação.** A criação e a limpeza de sessões de espelhamento e extensão foram testadas no ambiente de desenvolvimento. Imagem e entrada no AVNC, ciclo automático de abertura/fechamento do AVNC, instalação dos pacotes e recuperação após falhas ainda precisam de validação completa em hardware. Windows ainda não possui backend funcional.

## Requisitos

- Linux x86_64 com sessão **Hyprland/Wayland** ativa. Outros compositores e X11 ainda não são suportados.
- `adb`, `wayvnc`, `hyprctl` e regras USB adequadas ao dispositivo.
- Tablet Android com depuração USB ativada e autorização concedida ao computador; cabo USB que transporte dados.
- [AVNC](https://github.com/gujjwal00/avnc) instalado no Android. O aplicativo Android próprio ainda não existe.

No Arch Linux:

```bash
sudo pacman -S wayvnc android-tools android-udev
adb devices -l
```

O tablet precisa aparecer com estado `device`. Se aparecer `unauthorized`, aceite a autorização no Android. Se aparecer `no permissions`, confira as regras udev e reconecte o cabo. Não é necessário iniciar ADB TCP/IP.

## Instalar no Linux

Os pacotes da versão `0.1.0` são `TabletDisplay_0.1.0_amd64.AppImage`, `TabletDisplay_0.1.0_amd64.deb` e `TabletDisplay-0.1.0-1.x86_64.rpm`. Eles são preparados localmente em `release-dist/v0.1.0/` e devem ser anexados como assets de uma GitHub Release pelo mantenedor. A branch de release, sozinha, não disponibiliza os instaladores para download. Após baixar os três arquivos e `SHA256SUMS` no mesmo diretório, confira:

```bash
sha256sum -c SHA256SUMS
```

### Arch Linux: AppImage

Instale antes as dependências do sistema acima. No diretório onde está o arquivo:

```bash
chmod +x TabletDisplay_0.1.0_amd64.AppImage
./TabletDisplay_0.1.0_amd64.AppImage
```

O AppImage inclui a interface, mas **não** substitui WayVNC, ADB, Hyprland, regras USB nem componentes Wayland do sistema. Ainda não há PKGBUILD.

### Debian/Ubuntu: DEB

Somente em instalações que já tenham Hyprland e as dependências externas disponíveis. Esse pacote ainda não foi testado nessas distribuições.

```bash
sudo apt install ./TabletDisplay_0.1.0_amd64.deb
```

### Fedora: RPM

Também requer Hyprland, WayVNC, ADB e regras USB instalados separadamente. Esse pacote ainda não foi testado no Fedora.

```bash
sudo dnf install ./TabletDisplay-0.1.0-1.x86_64.rpm
```

Abra **TabletDisplay** pelo menu de aplicativos da sessão Hyprland. A página **Dependências** mostra as ferramentas ausentes.

## Primeira conexão

1. Conecte o tablet por USB, ative a depuração USB e autorize o computador no Android.
2. Em **Dispositivos**, confirme que ele aparece como autorizado. Se houver vários, selecione o desejado.
3. Em **Display**, escolha **Estender** ou **Espelhar**, monitor de origem, resolução, escala, taxa de atualização e posição. A sugestão inicial é 1920 × 1200, 125%, 60 Hz, à direita.
4. Clique em **Conectar tablet** no Dashboard ou Display. O aplicativo escolhe uma porta local livre, inicia o WayVNC e cria o túnel USB. Use a **porta mostrada na interface**; ela pode ser diferente de 5900.
5. A opção **Abrir e fechar AVNC automaticamente** vem ativada. Se o AVNC não abrir, abra-o manualmente e crie uma conexão com host `127.0.0.1` e a porta exibida. A abertura automática ainda não foi confirmada em todos os aparelhos.
6. Para terminar, clique em **Encerrar sessão** no cabeçalho ou **Desconectar tablet** no Dashboard/Display. O aplicativo encerra apenas a instância WayVNC, o túnel ADB e a saída virtual pertencentes à sessão. Se ele abriu o AVNC, tenta fechá-lo antes de remover o túnel. Essa ação força a parada de todo o pacote AVNC no tablet.

O estado **Conectado** significa que servidor e túnel estão prontos; não comprova que o AVNC já exibiu imagem. O toque do AVNC atua como ponteiro VNC quando suportado. Multitouch real, pressão de caneta, áudio e métricas de FPS/latência não estão implementados.

## Solução de problemas

| Sintoma | O que verificar |
| --- | --- |
| Tablet ausente ou `unauthorized` | `adb devices -l`, cabo de dados, tela desbloqueada e autorização USB. |
| `no permissions` | Regras USB da distribuição e permissões do usuário; reconecte o aparelho. |
| Dependência indisponível | Página **Dependências**; no Arch, instale `wayvnc android-tools android-udev` e entre na sessão Hyprland. |
| AVNC não mostra imagem | Host `127.0.0.1`, porta **atual** na GUI, sessão ativa e página **Logs**. |
| AVNC não abre automaticamente | Abra-o manualmente e conecte ao host/porta da GUI; consulte **Logs**. |
| Aviso de monitores sobrepostos | Encerre a sessão pela GUI, atualize monitores e escolha outra posição. |
| AppImage não inicia | Permissão de execução, arquitetura x86_64 e bibliotecas Wayland; execute pelo terminal para ver o erro. |
| App fechou, saída ficou ativa | Reinicie o TabletDisplay para tentar recuperação. A GUI também oferece **Encerrar sessão** para uma sessão antiga recuperável. |

O TabletDisplay não executa `adb kill-server`, não faz `pkill` global e não expõe o WayVNC em `0.0.0.0`. Se o cabo for removido antes da desconexão, o comando de fechar AVNC não consegue chegar ao Android naquele instante.

## Compilar a partir do código

Instale Node.js 20+, pnpm 10+, Rust e os [pré-requisitos oficiais do Tauri 2 para Linux](https://v2.tauri.app/start/prerequisites/), além das dependências de execução. Na raiz do projeto:

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

Para compilar executável e pacotes:

```bash
pnpm tauri build --bundles appimage,deb,rpm
```

Os resultados ficam em `src-tauri/target/release/` e `src-tauri/target/release/bundle/`. Verificações:

```bash
pnpm build
pnpm lint
pnpm format:check
pnpm test
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Os testes de rotina não criam monitores reais. Os testes Rust de hardware são ignorados por padrão e devem ser executados somente em uma sessão de desenvolvimento controlada. Veja [o registro de validação](docs/VALIDATION.md), [a arquitetura](ARCHITECTURE.md), [o roadmap](ROADMAP.md) e [as notas da versão](releases/v0.1.0/README.md).

## Referência

A experiência visual foi inspirada no [scrcpy-gui](https://github.com/kil0bit-kb/scrcpy-gui), licenciado sob MIT. Nenhum código nem asset desse projeto foi copiado. O scrcpy não é usado para transmitir o desktop ao Android.
