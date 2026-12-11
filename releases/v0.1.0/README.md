# TabletDisplay 0.1.0 — Linux (pré-lançamento)

Esta versão prepara o MVP de desktop para **Linux x86_64 com Hyprland**. É um pré-lançamento porque o fluxo de imagem/entrada no AVNC e a instalação dos pacotes ainda precisam ser confirmados em hardware por usuários finais.

## O que está implementado

- Descoberta ADB de dispositivos autorizados e descoberta de monitores Hyprland.
- Modos espelhado e estendido, com saída headless criada pela sessão no modo estendido.
- Configuração de resolução, escala, frequência e posição; prevenção de sobreposição com saídas existentes.
- WayVNC em localhost, túnel USB ADB reverse e porta escolhida dinamicamente quando a preferida está ocupada.
- Botões de conexão e desconexão, logs, preferências por dispositivo e opção de abrir/fechar AVNC automaticamente.
- Registro de recursos da sessão para limpeza e tentativa de recuperação após reinicialização do backend.

## Arquivos para anexar à GitHub Release

| Arquivo local em `release-dist/v0.1.0/` | Distribuição pretendida |
| --- | --- |
| `TabletDisplay_0.1.0_amd64.AppImage` | Arch Linux e outras distribuições x86_64 com Hyprland |
| `TabletDisplay_0.1.0_amd64.deb` | Debian/Ubuntu x86_64 com Hyprland |
| `TabletDisplay-0.1.0-1.x86_64.rpm` | Fedora/RHEL x86_64 com Hyprland |
| `SHA256SUMS` | Verificação dos três pacotes |

Os pacotes **não** são incluídos no Git. O AppImage excede o limite de 100 MB por arquivo do GitHub; os três instaladores devem ser publicados como assets da GitHub Release. O arquivo de checksums está versionado nesta pasta e copiado para `release-dist/v0.1.0/`. O diretório de distribuição local é ignorado pelo Git.

## Instalação e uso

Siga o [README principal](../../README.md). Antes de abrir o aplicativo, instale `wayvnc`, `adb` e as regras USB da distribuição, e inicie uma sessão Hyprland. No Arch:

```bash
sudo pacman -S wayvnc android-tools android-udev
```

Para verificar os arquivos da release, mantenha os três pacotes e `SHA256SUMS` no mesmo diretório e execute `sha256sum -c SHA256SUMS`.

## Validação e limitações

O registro de testes está em [docs/VALIDATION.md](../../docs/VALIDATION.md). Criação e encerramento de sessões foram testados no computador de desenvolvimento. A exibição de imagem, entrada do AVNC, Wi-Fi desligado, ciclo automático do AVNC, recuperação após crash e instalação dos pacotes ainda não têm validação completa. Windows, multitouch real, caneta, áudio e codificação de vídeo própria não estão implementados.

## Publicação pelo mantenedor

1. Com a chave SSH `eihror` disponível no agente, envie `main` e `release/0.1.0` para `origin`.
2. Crie a GitHub Release como **pre-release**, apontando para a branch `release/0.1.0`, com tag `v0.1.0`.
3. Anexe os quatro arquivos de `release-dist/v0.1.0/`. Cole este texto nas notas da release.
4. Após o upload, baixe os assets e confirme `sha256sum -c SHA256SUMS`.

O `origin` configurado é `eihror:eihror/TabletDisplay.git`. Nenhum `git push` nem publicação da GitHub Release faz parte do preparo local.
