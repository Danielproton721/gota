# Gota

Widgets de vidro para a área de trabalho do Windows, em Rust + Direct3D 11. Relógio, calendário, desempenho e música num vidro que entorta o que está atrás e abre a luz em cores nas quinas.

**[Site e download](https://gota-widgets.vercel.app)** · Windows 11, 64 bits · instalador de 1 MB

![Widgets do Gota no tema Liquid Glass, sobre um papel de parede de listras](site/img/liquid.webp)
![Os mesmos widgets no tema Windows Vista, sobre um campo verde](site/img/vista.webp)

## Licença

O código é aberto para a comunidade, com um limite: nada de uso comercial. Vale a [PolyForm Noncommercial 1.0.0](LICENSE.md):

- **Pode**: ler, estudar, compilar, usar, customizar e compartilhar a sua versão, sem fins comerciais.
- **Precisa**: levar junto a licença e o crédito (a linha `Required Notice` do fim do arquivo).
- **Não pode**: vender, embutir em produto pago ou usar com qualquer outro fim comercial.

Vai distribuir a sua versão? Troque o nome do app e o endereço `SITE`, em `src/novidades.rs`. Sem isso, ela se atualiza sozinha para o Gota original.

Este resumo só ajuda a entender; o que vale é o texto da licença. Para uso comercial, abra uma issue e peça autorização.

© 2026 Danielproton721. Projeto independente, sem vínculo com a Apple nem com a Microsoft. Liquid Glass é da Apple; Windows e Windows Vista são da Microsoft.

## Uso

- **Arrastar**: move o widget. Perto de outro, os dois se fundem; ao soltar, ele encaixa no alinhamento do vizinho.
- **Clicar**: solta bolhas. No widget de música, os botões controlam o player.
- **Botão direito** no widget, ou o ícone da gota na bandeja: menu rápido, com esconder um ou todos os widgets, atualizações e novidades.
- **Personalizar**: clique no ícone da bandeja, ou abra o Gota de novo. Tem quatro abas:
  - *Vidro*: cantos, desfoque, opacidade, refração, prisma, luz nas bordas, sombra e bolhas.
  - *Estilos*: relógio (vidro, placa, ponteiros), 12 ou 24 horas, traço, data, e player (completo, compacto, capa grande).
  - *Widgets*: quais aparecem na tela, tamanho e iniciar com o Windows.
  - *Desempenho*: processador, placa de vídeo, memória, temperaturas e quais discos aparecem (até seis).
  - No rodapé ficam a versão instalada e o botão *Verificar atualização*, que vira *Atualizar para a x.y.z* quando há versão nova. *Relatar bug* abre um formulário no site.

**Temperaturas.** A da placa de vídeo vem do próprio Windows e vale para NVIDIA, AMD e Intel. A do processador o Windows não entrega
a programas comuns: o Gota a lê do Core Temp ou do MSI Afterburner quando um deles está aberto, ou da zona térmica da placa-mãe,
comum em notebooks. Sem nenhuma das três, o anel mostra só o uso. Instalar um driver próprio resolveria, mas exigiria
administrador e faria antivírus e antitrapaça de jogos desconfiarem do app.

Cada tema guarda os próprios ajustes de aparência. Tudo fica em `gota.cfg`, ao lado do executável.

## Instalador

É o mesmo executável: com "instalador" no nome ele abre a instalação; instalado, roda os widgets; com `--desinstalar`, remove.
Instala só para o usuário atual, em `%LOCALAPPDATA%\Programs\Gota`, e aparece em Configurações > Aplicativos.
Quem gera é o `lanca.ps1`, que também mantém o SHA-256 do site em dia.

Para testar sem tocar no sistema (ou rodar uma segunda cópia ao lado da instalada), defina `GOTA_TESTE=<pasta>` e use `--instalar-silencioso` ou `--desinstalar-silencioso`.

## Atualização

25 segundos depois de abrir, e a cada 12 horas, ele lê `https://gota-widgets.vercel.app/versao.txt`.
Havendo versão maior, mostra o que mudou desde a versão da pessoa, com **Atualizar agora** e **Pular esta versão**; fechar no X é "depois".
Quem pula só volta a ser avisado na versão seguinte. Jogos e apresentações em tela cheia não são interrompidos.
Depois de atualizar, o app reabre com o log do que mudou desde a versão anterior. O log fica em "Novidades desta versão", na bandeja, e abre sem internet:
é o `novidades.txt`, que vai dentro do executável.
Sem internet, ele fica quieto e tenta de novo em 1 hora. No painel e na bandeja há "Verificar atualização" e a chave para desligar os avisos.

A troca só acontece se o tamanho e o SHA-256 do arquivo baixado baterem com o `versao.txt`. Ajustes, atalhos e início com o Windows ficam como estavam.

Para ensaiar sem publicar: `GOTA_TESTE=<pasta>` com `GOTA_ORIGEM=<porta>` faz o app procurar em `http://localhost:<porta>`.

## Site

`site/` é uma página pronta, sem dependências: basta hospedar a pasta inteira, com o instalador dentro.
A abertura guiada pela rolagem está em `site/viagem.js`; sem WebGL2 ou com movimento reduzido, a página cai numa versão simples.

O formulário de `site/relatar.html` manda o relato para `site/api/relato.mjs`, que cria uma issue neste repositório com a etiqueta `relato`. Quem relata não precisa de conta.
A função usa a variável `GITHUB_RELATOS`, uma chave do GitHub só com permissão de escrever issues aqui. Sem ela, a página oferece abrir o GitHub com o texto preenchido.
Para conferir a função sem rede: `node testes/relato.mjs`.

## Vídeo

O vídeo de demonstração é montado no Remotion (`video/`) com o app filmado de verdade, quadro a quadro e fora da tela:

    cargo build --profile rapido --features filme      # só esta versão sabe filmar
    python video/fundos.py <pasta>                     # papéis de parede em 2880x1620
    bash video/filma.sh <gota.exe> <pasta> [tomada]    # segue os roteiros de mouse em video/roteiros

Copie os `.mp4` para `video/public/`, junte os `.json` em `video/src/trilhas.json` (um campo por tomada) e, dentro de `video/`,
rode `npm install`, `node som.mjs public/trilha.wav` e `npm run render`. Trilha e efeitos são sintetizados pelo `som.mjs`.

## Compilar

Precisa do Rust (MSVC) e do Windows SDK, que traz o `fxc.exe`.

    cargo build --release            # final, 2 minutos
    cargo build --profile rapido     # para mexer no código, segundos

O caminho da pasta `target` precisa ser curto; se passar de 260 caracteres, use `CARGO_TARGET_DIR`.

## Onde fica o quê

| Arquivo | Papel |
|---|---|
| `src/vidro.hlsl` | os dois temas: refração, prisma, bolhas, Aero |
| `src/fundo.rs` | captura ao vivo do papel de parede (funciona com Wallpaper Engine) |
| `src/gpu.rs` | Direct3D e DirectComposition |
| `src/fisica.rs` | molas e bolhas |
| `src/sensores.rs` | uso, temperaturas e discos, numa tarefa separada |
| `src/widgets.rs` | o conteúdo e os estilos de cada widget |
| `src/config.rs` | todas as opções, com os padrões de cada tema |
| `src/painel.rs` | painel de personalização |
| `src/instalador.rs` | instalador, desinstalador e troca de versão |
| `src/novidades.rs` | busca de versão nova e a janela do aviso |
| `novidades.txt` | o log de cada versão, da mais nova para a mais antiga |
| `lanca.ps1` | prepara e publica uma versão nova |
| `src/ui.rs` | peças que o painel e o instalador dividem |
| `recursos/icone.py` | desenha o ícone (precisa do Pillow) |
| `src/pincel.rs` | texto, anéis e ícones |
| `src/musica.rs` | música tocando agora |
| `src/main.rs` | janelas, mouse, menu e o laço principal |

## Conferência

- `gota.exe --foto saida.bmp [--tema liquid|vista] [--espera 2] [--x 1920]` grava uma foto do wallpaper com os widgets.
- `--ajuste "liquid.cantos=80;bolhas=2"` muda opções só naquela execução; `--demo` usa dados de exemplo; `--fundo arq.raw` troca o papel de parede.
- `--ensaio "painel|toque:x0,y0,x1,y1"` clica no painel fora da tela; `--fotos-painel` e `--fotos-instalador <pasta>` gravam as telas.
- `gota.exe --sensores` escreve no terminal o que o PC entrega: uso, temperaturas e discos.
- `GOTA_LOG=1` mostra os quadros por segundo; `GOTA_SEMPRE=1` desliga a pausa automática, para medir.

## Referências

Valores de refração e regras de uso do material: [xenitV1/liquid-glass-skill](https://github.com/xenitV1/liquid-glass-skill) (MIT).
Nenhum código de terceiros foi copiado.
