#!/bin/bash
# Filma as quatro tomadas. Uso: filma.sh <gota.exe com --features filme> <pasta com os fundos .raw e onde saem os vídeos> [tomada]
G="$1"; D="$2"; R="$(dirname "$0")/roteiros"; p(){ awk -v l="$1" 'BEGIN{n=split(l,a," ");for(i=1;i<=n;i++){split(a[i],b,",");printf "widget%d=%s,%d,%d;",i-1,b[1],b[2]*1.5,b[3]*1.5}}'; }
f(){ [ -z "$ALVO" ] || [ "$ALVO" = "$1" ] || return 0; "$G" --demo --filme "$D/$1.mp4" --roteiro "$R/$1.txt" --fundo "$D/$2.raw" --aumento "$3" --ajuste "liquid.desfoque=55;bolhas=$5;$(p "$4")$6"; echo "$1 $?"; }
ALVO="$3"
f mesa listras 1.22 "1,960,300 1,380,470 1,960,702 1,1448,707" 0
f estilos listras 1.3 "1,600,330 0,1,1 0,1,1 1,600,750" 1
f vidro listras 1.6 "0,1,1 1,600,390 1,600,706 0,1,1" 1
f vista campo 1.22 "1,584,270 1,340,545 1,828,532 1,584,791" 1 "liquid.relogio=2;vista.relogio=2"
