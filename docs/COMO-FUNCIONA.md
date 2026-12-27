# Como o Gota funciona

O lado de dentro: uso em detalhe, instalador, atualização e compilação. A apresentação está no [README](../README.md).

## Uso

- **Arrastar**: move o widget. Perto de outro, os dois se fundem; ao soltar, ele encaixa no alinhamento do vizinho.
- **Clicar**: solta bolhas. No widget de música, os botões controlam o player; no do fone, o estojo abre de novo.
- **No tema Windows 98**: o × do título esconde o widget e o ? abre o painel. No calendário, as setas trocam o mês e o ano, e o dia grande volta para hoje.
- **No tema Painel**: gire o botão do rádio, ou role a roda do mouse sobre ele, para mudar o volume do Windows. RPT repete e RDM embaralha, se o player aceitar. No 1×1 do desempenho e dos limites, um clique troca o mostrador.
- **Botão direito** no widget, ou o ícone da gota na bandeja: menu rápido, com esconder um ou todos os widgets, atualizações e novidades.
- **Personalizar**: clique no ícone da bandeja, ou abra o Gota de novo. Tem cinco abas:
  - *Vidro*: cantos, desfoque, opacidade, refração, prisma, luz nas bordas, sombra e bolhas. No Windows 98 a aba vira *Janela*: cor do título, opacidade e sombra. No Painel ela vira *Painel*: luz, tela do relógio, ponteiro, brilho, reflexo do vidro, a partida e o tremor na faixa vermelha.
  - *Estilos*: relógio (vidro, placa, ponteiros), 12 ou 24 horas, traço, data, e player (completo, compacto, capa grande).
  - *Widgets*: quais aparecem na tela, o formato (2×1 ou 1×1) e o tamanho de cada um, e iniciar com o Windows.
    O 1×1 tem 180 de lado: dois, com o vão de 20 entre eles, dão os 380 de um 2×1. No relógio, o 1×1 é o estilo de ponteiros. Quem está encostado numa borda da tela continua encostado ao mudar de formato.
  - *Desempenho*: processador, placa de vídeo, memória RAM, temperaturas e quais discos aparecem (até seis).
  - *IA*: quais aparecem (Claude, Codex, DeepSeek), a chave da DeepSeek, qual limite fica no anel de fora e o efeito dos anéis.
  - No rodapé ficam a versão instalada e o botão *Verificar atualização*, que vira *Atualizar para a x.y.z* quando há versão nova. *Relatar bug* abre um formulário no site.

**Limites de IA.** Tudo é lido numa tarefa separada, uma vez por segundo e só quando o widget está à vista.

*O ritmo.* Cada limite tem uma duração e uma hora para renovar, então dá para saber quando ele começou. Se pelo menos um décimo do tempo e um décimo do limite já passaram,
o Gota divide um pelo outro: se no ritmo médio o limite acaba antes de renovar, o anel fica âmbar. *Resta*, o mesmo número do meio do anel, é o que falta do limite mais apertado, dividido pelos dias até renovar.
O anel de fora é a semana e o de dentro, as 5 horas; a aba *IA* inverte os dois.

*Claude.* São três coisas da pasta do Claude Code (`%USERPROFILE%\.claude` ou `CLAUDE_CONFIG_DIR`):
o estado de cada sessão aberta, em `sessions`; os números de uso no fim de cada conversa, em `projects`; e o último limite do plano que o próprio
Claude Code guardou, em `.claude.json`. O limite some depois de uma hora ou quando a janela dele vence, para não mostrar número velho.
Para o limite não envelhecer, o Gota roda `claude -p /usage` sem janela, em prioridade baixa: a cada 2 minutos com o Claude em uso, a cada 30 parado, e logo depois que a janela de 5 horas renova.
Quem fala com a conta é o Claude Code; o comando não chama o modelo, não abre sessão e não carrega plugins nem servidores MCP. Se ele responder que falta entrar, o anel vira um botão que abre `claude auth login`.
Sem o Claude Code do terminal, ou numa conta sem limite de plano, o anel mostra o contexto.
Com várias sessões, aparece a que espera a pessoa; depois, a que trabalha; entre duas iguais, a do último pedido. As que só estão abertas, sem nenhum pedido, ficam fora da conta.
Cada sessão regrava o `.claude.json`, então um limite mais velho que o já mostrado é ignorado.
A porcentagem do contexto é a do ponto em que o Claude Code resume a conversa (400 mil tokens nos modelos atuais, ou o que estiver em `modelSettings`).
Os tokens de hoje somam entrada, escrita de cache e saída de todas as conversas; a releitura do cache fica de fora.

*Codex.* A cada resposta, o Codex anota os limites da conta no registro da sessão (`%USERPROFILE%\.codex\sessions` ou `CODEX_HOME`). O Gota lê o fim do registro mais novo e pega só os números.
Nada é consultado na internet, então vale o último uso neste PC. Se a janela já venceu, o limite volta a zero com a nota *renovou*.

*DeepSeek.* A cada 10 minutos, um `GET https://api.deepseek.com/user/balance` com a chave que a pessoa colou no painel. A chave fica no Gerenciador de Credenciais do Windows (`Gota/DeepSeek`),
não aparece na tela, não vai para o `gota.cfg` e não segue redirecionamento. *Tirar chave* e o desinstalador a apagam.

O texto das conversas não é guardado nem enviado, e as credenciais do Claude e do Codex nunca são abertas.

**Fone Bluetooth.** O nome, a conexão e a bateria são os que o Windows já guarda de cada aparelho pareado, lidos uma vez por segundo com o widget ligado. É o mesmo número de *Configurações > Bluetooth*: em muitos fones ele anda de dez em dez e demora um pouco para mudar.

*Cada lado e o estojo.* Os AirPods, os Beats e muitos parecidos anunciam essas cargas por Bluetooth de baixa energia, num aviso aberto que qualquer aparelho por perto recebe. O Gota só escuta, sem se conectar a nada: 6 segundos a cada meio minuto, com o fone conectado e o widget à vista. Se o fone não anuncia, as tentativas passam a uma a cada 5 minutos.
O aviso não diz de quem é, então ele só vale se vier de perto e combinar com o modelo do fone pareado ou, sem o modelo, com a bateria que o Windows mostra. Assim o fone de quem está ao lado fica de fora.

*Headphone ou fone de ouvido.* O Bluetooth não conta: os dois se apresentam do mesmo jeito. Nos da Apple e da Beats o Gota decide pelo modelo; nos outros, pelo nome (WH-1000XM4 é headphone, Galaxy Buds é fone de ouvido). Sem pista, mostra fone de ouvido. A escolha feita em *Tipo de fone*, no botão direito, vale para aquele aparelho e fica no `gota.cfg` com um número calculado a partir do endereço, não com o endereço.

*O desenho.* Fone, estojo e headphone são descritos por fórmulas de distância e desenhados na hora, sem nenhuma imagem no app. Parados, ficam guardados e não custam nada.

**Atrás dos programas.** Os widgets ficam logo acima da janela dos ícones e abaixo de todo o resto. A ordem é conferida a cada segundo e a cada troca de programa: descer é na hora, e subir junto com a área de trabalho (Win+D) espera 0,12 s, porque um clique nela pode trazê-la para a frente por um instante.
O Windows não deixa um programa comum se encaixar atrás da janela de outro aberto como administrador, como fazem algumas docas. Nesse caso o Gota se encaixa pela própria área de trabalho.

**Som, no tema Painel.** As barras vêm da saída de áudio do Windows (captura *loopback* do WASAPI), lida só com música tocando e o rádio à vista. Cada trecho vira 24 alturas e é descartado na hora: nada é gravado nem enviado. O volume é o geral do Windows, e o botão acompanha quando ele muda por fora.
Em tela pequena, os widgets desse tema encolhem até 70% para tudo caber.

**Temperaturas.** A da placa de vídeo vem do próprio Windows e vale para NVIDIA, AMD e Intel. A do processador o Windows não entrega
a programas comuns: o Gota a lê do Core Temp ou do MSI Afterburner quando um deles está aberto, ou da zona térmica da placa-mãe,
comum em notebooks. Sem nenhuma das três, o anel mostra só o uso. Instalar um driver próprio resolveria, mas exigiria
administrador e faria antivírus e antitrapaça de jogos desconfiarem do app.

Cada tema guarda os próprios ajustes de aparência. Tudo fica em `gota.cfg`, ao lado do executável.

## Instalador

É o mesmo executável: com "instalador" no nome ele abre a instalação; instalado, roda os widgets; com `--desinstalar`, remove.
Instala só para o usuário atual, em `%LOCALAPPDATA%\Programs\Gota`, e aparece em Configurações > Aplicativos.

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

## Compilar

Precisa do Rust (MSVC) e do Windows SDK, que traz o `fxc.exe`.

    cargo build --release            # final, 2 minutos
    cargo build --profile rapido     # para mexer no código, segundos

O caminho da pasta `target` precisa ser curto; se passar de 260 caracteres, use `CARGO_TARGET_DIR`.

## Onde fica o quê

| Arquivo | Papel |
|---|---|
| `src/vidro.hlsl` | o material dos quatro temas: refração, prisma, bolhas, Aero, a janela cinza e os ponteiros do Painel |
| `src/retro.rs` | o tema Windows 98: janelas, botões, relógios, calendário e player |
| `src/carro.rs` | o tema Painel: mostradores, telas de cristal líquido, rádio e a partida |
| `src/som.rs` | volume do Windows e as barras do som, só no tema Painel |
| `src/pele.rs` | a cara do painel e dos avisos em cada tema |
| `src/fundo.rs` | captura ao vivo do papel de parede (funciona com Wallpaper Engine) |
| `src/gpu.rs` | Direct3D e DirectComposition |
| `src/tela.rs` | monitores, zoom de cada um e tamanho do texto do Windows |
| `src/fisica.rs` | molas e bolhas |
| `src/sensores.rs` | uso, temperaturas e discos, numa tarefa separada |
| `src/ia.rs` | o widget de limites: Codex, DeepSeek, a conta do ritmo e a tarefa que lê tudo |
| `src/claude.rs` | estado, contexto, tokens e limite do Claude Code |
| `src/fone.rs` | o fone Bluetooth: qual é, de que tipo, se está conectado e quanta bateria tem |
| `src/estojo.rs` | o fone, o estojo e o headphone em 3D, e a animação deles |
| `src/cartao.rs` | o aviso no canto da tela quando o fone conecta ou cai |
| `src/widgets.rs` | o conteúdo e os estilos de cada widget |
| `src/config.rs` | todas as opções, com os padrões de cada tema |
| `src/painel.rs` | painel de personalização |
| `src/instalador.rs` | instalador, desinstalador e troca de versão |
| `src/novidades.rs` | busca de versão nova e a janela do aviso |
| `novidades.txt` | o log de cada versão, da mais nova para a mais antiga |
| `src/ui.rs` | peças que o painel e o instalador dividem |
| `recursos/icone.py` | desenha o ícone (precisa do Pillow) |
| `src/pincel.rs` | texto, anéis e ícones |
| `src/musica.rs` | música tocando agora |
| `src/main.rs` | janelas, mouse, menu e o laço principal |

## Conferência

- `gota.exe --foto saida.bmp [--tema liquid|vista|98|painel] [--espera 2] [--x 1920]` grava uma foto do wallpaper com os widgets.
- `--ajuste "liquid.cantos=80;bolhas=2"` muda opções só naquela execução; `--demo` usa dados de exemplo; `--fundo arq.raw` troca o papel de parede.
- `--ensaio "painel|toque:x0,y0,x1,y1"` clica no painel fora da tela; `--fotos-painel` e `--fotos-instalador <pasta>` gravam as telas.
- `gota.exe --sensores` escreve no terminal o que o PC entrega: uso, temperaturas e discos.
- `gota.exe --ia` escreve no terminal o que o widget de limites lê, e quanto tempo leva.
- `gota.exe --fone` escreve no terminal os fones pareados e o que eles anunciam, por 20 segundos; `--fotos-fone <pasta>` grava os desenhos.
- `gota.exe --som` mostra por três segundos o volume e as barras que o tema Painel lê.
- `GOTA_LOG=1` mostra os quadros por segundo; `GOTA_SEMPRE=1` desliga a pausa automática, para medir.

## Referências

Valores de refração e regras de uso do material: [xenitV1/liquid-glass-skill](https://github.com/xenitV1/liquid-glass-skill) (MIT).
Nenhum código de terceiros foi copiado.
