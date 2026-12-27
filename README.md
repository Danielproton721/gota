<p align="center">
  <img src="docs/logo.png" width="112" alt="Ícone do Gota: uma gota de vidro entortando listras">
</p>

<h1 align="center">Gota</h1>

<p align="center">
  <strong>Widgets de vidro para a área de trabalho do Windows, em Rust.</strong><br>
  Relógio, calendário, desempenho, música e limites de IA num vidro que entorta o que está atrás e abre a luz em cores nas quinas.
</p>

<p align="center">
  <a href="https://github.com/Danielproton721/gota/releases/latest"><img src="https://img.shields.io/github/v/release/Danielproton721/gota?label=vers%C3%A3o&style=flat-square&labelColor=2a2a2c&color=e8e8ea&cacheSeconds=3600" alt="Última versão"></a>
  <img src="https://img.shields.io/badge/Windows%2011-64%20bits-e8e8ea?style=flat-square&labelColor=2a2a2c" alt="Windows 11, 64 bits">
  <img src="https://img.shields.io/badge/Rust-Direct3D%2011-e8e8ea?style=flat-square&labelColor=2a2a2c&logo=rust&logoColor=white" alt="Feito em Rust, com Direct3D 11">
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/licen%C3%A7a-n%C3%A3o%20comercial-e8e8ea?style=flat-square&labelColor=2a2a2c" alt="Licença não comercial"></a>
</p>

<p align="center">
  <a href="#baixar"><strong>Baixar</strong></a>
  &nbsp;·&nbsp;
  <a href="https://gota-widgets.vercel.app">Site</a>
  &nbsp;·&nbsp;
  <a href="#como-fica">Prints</a>
  &nbsp;·&nbsp;
  <a href="https://gota-widgets.vercel.app/relatar">Relatar um bug</a>
  &nbsp;·&nbsp;
  <a href="docs/COMO-FUNCIONA.md">Como funciona</a>
</p>

<p align="center">
  <a href="https://gota-widgets.vercel.app/video"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/tema-liquid.webp"><img src="docs/demo.webp" width="100%" alt="Demonstração: widgets de vidro se fundindo, mudando de forma e trocando de tema"></picture></a>
  <br>
  <sub><a href="https://gota-widgets.vercel.app/video">Ver o vídeo completo, com som</a> (42 segundos)</sub>
</p>

## Como fica

<table>
  <tr>
    <td width="50%"><img src="docs/tema-liquid.webp" alt="Widgets e painel no tema Liquid Glass, sobre listras"><br><sub><b>Liquid Glass</b>: transparente, com refração de verdade e prisma nas quinas</sub></td>
    <td width="50%"><img src="docs/tema-vista.webp" alt="Widgets e painel no tema Windows Vista, sobre um campo verde"><br><sub><b>Windows Vista</b>: o Aero de 2007, com desfoque, reflexo e aurora</sub></td>
  </tr>
  <tr>
    <td><img src="docs/tema-98.webp" alt="Widgets e painel no tema Windows 98, com relógio de ponteiros"><br><sub><b>Windows 98</b>: janelas cinza, botões em relevo e calendário que folheia</sub></td>
    <td><img src="docs/tema-98-tijolo.webp" alt="Widgets e painel no tema Windows 98 com o título cor de tijolo e o relógio digital"><br><sub>O mesmo tema com outra cor de título: são seis, aqui com o relógio digital</sub></td>
  </tr>
  <tr>
    <td><img src="docs/tema-painel.webp" alt="Widgets e painel no tema Painel: conta-giros, tanques, rádio de carro e relógio de cristal líquido"><br><sub><b>Painel</b>: conta-giros, tanque e rádio, na estética do automobilismo dos anos 2000</sub></td>
    <td><img src="docs/tema-painel-verde.webp" alt="O mesmo tema com luz verde, tela âmbar e ponteiros brancos"><br><sub>O mesmo tema com luz verde, tela âmbar e ponteiros brancos</sub></td>
  </tr>
</table>

### Relógio e player, em três estilos cada

<table>
  <tr>
    <td width="33%"><img src="docs/relogio-vidro.webp" alt="Relógio com dígitos de vidro"><br><sub><b>Vidro</b>: os dígitos são o próprio vidro</sub></td>
    <td width="33%"><img src="docs/relogio-placa.webp" alt="Relógio digital sobre uma placa de vidro"><br><sub><b>Placa</b>: hora e data, 12 ou 24 horas</sub></td>
    <td width="33%"><img src="docs/relogio-ponteiros.webp" alt="Relógio de ponteiros num disco de vidro"><br><sub><b>Ponteiros</b>: um disco com segundos</sub></td>
  </tr>
  <tr>
    <td><img src="docs/player-completo.webp" alt="Player completo com capa, tempo e controles"><br><sub><b>Completo</b>: capa, tempo e controles</sub></td>
    <td><img src="docs/player-compacto.webp" alt="Player compacto em uma linha"><br><sub><b>Compacto</b>: tudo numa linha</sub></td>
    <td><img src="docs/player-capa.webp" alt="Player com a capa do disco em destaque"><br><sub><b>Capa grande</b>: o disco em destaque</sub></td>
  </tr>
</table>

### Largo ou quadrado

<table>
  <tr>
    <td width="50%"><img src="docs/formato-liquid.webp" alt="Tema Liquid Glass: Desempenho e Limites de IA quadrados, lado a lado, em cima do player largo"></td>
    <td width="50%"><img src="docs/formato-vista.webp" alt="Tema Windows Vista: Limites de IA e calendário quadrados em cima do Desempenho largo"></td>
  </tr>
  <tr>
    <td><img src="docs/formato-98.webp" alt="Tema Windows 98: Desempenho e player quadrados em cima do calendário largo"></td>
    <td><img src="docs/formato-painel.webp" alt="Tema Painel: conta-giros do processador e tanque do Claude em cima do relógio de cristal líquido"></td>
  </tr>
</table>

Cada widget em 2×1 ou 1×1. Dois quadrados lado a lado têm a largura de um largo, e tudo se encaixa.

### Desempenho do PC

<table>
  <tr>
    <td width="50%"><img src="docs/desempenho-liquid.webp" alt="Widget de desempenho no tema Liquid Glass, com processador, placa de vídeo, memória RAM e três discos"></td>
    <td width="50%"><img src="docs/desempenho-vista.webp" alt="O mesmo widget no tema Windows Vista"></td>
  </tr>
</table>

Uso do processador, da placa de vídeo e da memória RAM, com temperaturas. O espaço nos discos é opcional: escolha quais aparecem.

### Limites de IA

<table>
  <tr>
    <td width="50%"><img src="docs/ia-liquid.webp" alt="Widget de limites no tema Liquid Glass: Claude e Codex com dois anéis cada, e o saldo da DeepSeek"></td>
    <td width="50%"><img src="docs/ia-vista.webp" alt="O mesmo widget no tema Windows Vista"></td>
  </tr>
  <tr>
    <td><img src="docs/ia-98.webp" alt="O mesmo widget no tema Windows 98, com anéis de luzes"></td>
    <td><img src="docs/ia-painel.webp" alt="O mesmo widget no tema Painel, com um tanque de combustível e uma tela de cristal líquido por IA"></td>
  </tr>
</table>

Claude, Codex e DeepSeek num widget só: quanto do limite já foi, quando renova e quanto dá para gastar por dia. Se, no ritmo atual, ele acabar antes de renovar, o anel fica âmbar e o widget diz em quanto tempo. Você escolhe quais aparecem na aba *IA*.

- **Claude**: o limite da semana e o de 5 horas, o que o [Claude Code](https://code.claude.com/docs) está fazendo agora, o contexto da sessão e os tokens novos de hoje. O anel gira enquanto ele trabalha e pulsa quando precisa de você. Precisa do Claude Code do terminal, 2.1.292 ou mais novo, com um plano que tenha limite; se faltar entrar na conta, clique no anel.
- **Codex**: o plano e os limites que o próprio Codex anota no PC a cada resposta. Vale o último uso neste PC.
- **DeepSeek**: o saldo da conta na API. Copie a sua chave e clique em *Colar chave*. Ela fica no Gerenciador de Credenciais do Windows e só vai para `api.deepseek.com`, na consulta oficial de saldo.

O Gota não abre as credenciais do Claude nem do Codex, não envia suas conversas e não tem ligação com nenhuma das três empresas. O limite do Claude vem do comando oficial `/usage`, que não gasta tokens.

### Fone Bluetooth

<p align="center">
  <picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/fone.webp"><img src="docs/fone-anda.webp" width="480" alt="Aviso no canto da tela: o estojo abre, os fones saem, e aparece a carga de cada lado e do estojo"></picture>
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/fone-liquid.webp" alt="Widget do fone no tema Liquid Glass, com três anéis: lado esquerdo, lado direito e estojo"></td>
    <td width="50%"><img src="docs/fone-vista.webp" alt="Widget com um headphone no tema Windows Vista e a bateria em 80%"></td>
  </tr>
  <tr>
    <td><img src="docs/fone-98.webp" alt="Widget do fone numa janela do Windows 98, com três barras de bateria"></td>
    <td><img src="docs/fone-painel.webp" alt="Widget com um headphone em pontos numa tela de cristal líquido, no tema Painel"></td>
  </tr>
</table>

O fone conecta, sai do estojo na tela e mostra a bateria. Se ele cair, um aviso aparece no canto. Fone de ouvido e headphone têm desenhos diferentes.

- **Cada lado e o estojo** aparecem nos AirPods e nos fones que anunciam a carga do mesmo jeito. Nos outros, vale a do fone inteiro, a mesma que o Windows mostra.
- **O tipo** é reconhecido pelo modelo ou pelo nome do aparelho. Se vier errado, escolha em *Tipo de fone*, no botão direito. O aviso também se desliga ali.

Tudo é lido no próprio PC, e nada é enviado.

### Tudo se ajusta no painel

<table>
  <tr>
    <td width="20%"><img src="docs/painel-vidro.webp" alt="Aba Vidro: cantos, desfoque, opacidade, refração e prisma"></td>
    <td width="20%"><img src="docs/painel-estilos.webp" alt="Aba Estilos: formatos do relógio e do player"></td>
    <td width="20%"><img src="docs/painel-widgets.webp" alt="Aba Widgets: quais aparecem na tela, o formato e o tamanho de cada um"></td>
    <td width="20%"><img src="docs/painel-desempenho.webp" alt="Aba Desempenho: medidas, temperaturas e discos"></td>
    <td width="20%"><img src="docs/painel-ia.webp" alt="Aba IA: Claude, Codex e DeepSeek, qual limite fica no anel de fora e o efeito dos anéis"></td>
  </tr>
</table>

## O que ele faz

- **Vidro de verdade.** A refração segue a lei de Snell e funciona sobre qualquer papel de parede, inclusive os animados do Wallpaper Engine.
- **Widgets que se fundem.** Chegue um perto do outro e eles se juntam como gotas. Ao soltar, cada um encaixa no alinhamento do vizinho.
- **Música do que já está tocando.** Mostra e controla qualquer player que use os controles de mídia do Windows, como Spotify e navegador. No tema Painel, o botão gira o volume do Windows e as barras acompanham o som.
- **Do seu jeito.** Cantos, desfoque, opacidade, refração, prisma, luz, sombra e bolhas, mais o formato (2×1 ou 1×1) e o tamanho de cada widget. Cada tema guarda os próprios ajustes, e o painel, o menu e os avisos mudam de cara junto.
- **Certo em cada monitor.** Cada widget segue o zoom do monitor em que está e o tamanho de texto escolhido no Windows. O painel abre na tela em que você clicou.
- **Leve.** Menos de 1% do processador e cerca de 50 MB de memória, medidos num Ryzen 5 2400G com RTX 3050. Se uma janela cobre os widgets, ele para de desenhar.
- **Um arquivo só.** O instalador tem menos de 2 MB, não pede administrador e sai por Configurações > Aplicativos.
- **Atualiza sozinho, se você quiser.** O app avisa quando sai versão nova, mostra o que mudou e deixa atualizar ou pular.

## Baixar

<p align="center">
  <a href="https://github.com/Danielproton721/gota/releases/latest/download/Gota-Instalador.exe"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/baixar-escuro.svg"><img src="docs/baixar-claro.svg" width="250" alt="Baixar para Windows"></picture></a>
  <br>
  <sub>Windows 11, 64 bits · menos de 2 MB · <a href="https://github.com/Danielproton721/gota/releases">todas as versões</a></sub>
</p>

Abra o instalador, escolha o tema e pronto. Para personalizar, clique na gota ao lado do relógio do Windows.

<details>
<summary><strong>O Windows mostrou um aviso ao abrir?</strong></summary>

<br>

O Gota ainda não tem assinatura digital, um certificado pago que diz ao Windows quem fez o programa. Por isso o SmartScreen avisa que não o reconhece, como faz com qualquer programa novo.

1. Clique em **Mais informações**.
2. Clique em **Executar assim mesmo**.

Só faça isso se você baixou por aqui ou pelo [site](https://gota-widgets.vercel.app). Para conferir o arquivo, rode `Get-FileHash Gota-Instalador.exe` no PowerShell e compare com o SHA-256 que está no rodapé do site.

</details>

<details>
<summary><strong>A temperatura do processador não aparece?</strong></summary>

<br>

O Windows não entrega essa leitura a programas comuns. Deixe o [Core Temp](https://www.alcpu.com/CoreTemp/) ou o MSI Afterburner aberto e ela aparece. A temperatura da placa de vídeo não precisa de nada disso.

</details>

## Compilar

Precisa do Rust (MSVC) e do Windows SDK.

```powershell
git clone https://github.com/Danielproton721/gota
cd gota
cargo build --release
```

O resto está em [Como o Gota funciona](docs/COMO-FUNCIONA.md): onde fica cada parte do código e os modos de teste.

## Participar

Achou um problema? [Conte aqui](https://gota-widgets.vercel.app/relatar) ou [abra uma issue](https://github.com/Danielproton721/gota/issues). Ideias e pull requests também são bem-vindos.

Vai distribuir a sua versão? Troque o nome do app e o endereço `SITE`, em `src/novidades.rs`. Sem isso, ela se atualiza sozinha para o Gota original.

## Licença

O código é aberto para a comunidade, com um limite: nada de uso comercial. Vale a [PolyForm Noncommercial 1.0.0](LICENSE.md).

- **Pode**: ler, estudar, usar, customizar e compartilhar a sua versão, sem fins comerciais.
- **Precisa**: levar junto a licença e o crédito (a linha `Required Notice` do fim do arquivo).
- **Não pode**: vender, embutir em produto pago ou usar com qualquer outro fim comercial.

Este resumo só ajuda a entender; o que vale é o texto da licença. Para uso comercial, abra uma issue e peça autorização.

<sub>© 2026 Danielproton721. Projeto independente, sem vínculo com as empresas citadas. Liquid Glass é da Apple; Windows, Windows Vista e Windows 98 são da Microsoft; Claude é da Anthropic, Codex é da OpenAI e DeepSeek é da DeepSeek. Os ícones das IAs são desenhos próprios, não os logotipos oficiais.</sub>
