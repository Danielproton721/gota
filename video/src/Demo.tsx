import { Audio } from "@remotion/media";
import { AbsoluteFill, Easing, Img, Interactive, interpolate, Sequence, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import { curva, ENTRA, passo, VIRA } from "./tempo";
import { FONTE, Titulo } from "./Titulo";
import { Tomada } from "./Tomada";

type C = [number, number][];
// Câmera única para o vídeo inteiro: ponto da tela em foco, aproximação e giros. Nunca para de repente.
const FOCO_X: C = [[2.9, 960], [4.0, 940], [5.0, 560], [6.6, 700], [7.6, 1150], [9.0, 1260], [10.2, 960], [11.6, 960], [12.6, 960], [13.8, 1010], [18.6, 1000], [19.4, 960], [20.4, 960], [21.4, 1030], [24.6, 1010], [26.4, 1020], [27.4, 960], [28.6, 960], [30.0, 1000], [33.6, 1010], [35.4, 960], [42, 960]];
const FOCO_Y: C = [[2.9, 540], [4.0, 540], [5.0, 600], [6.6, 690], [7.6, 640], [9.0, 610], [10.2, 440], [11.6, 540], [12.6, 540], [13.8, 532], [18.6, 535], [19.4, 540], [20.4, 540], [21.4, 552], [26.4, 552], [27.4, 540], [28.6, 540], [30.0, 565], [33.6, 565], [35.4, 540], [42, 540]];
const ZOOM: C = [[2.9, 1.02], [3.5, 1.0], [4.4, 0.86], [5.2, 1.16], [6.6, 1.36], [7.7, 1.08], [9.0, 1.12], [10.3, 0.98], [11.7, 0.7], [12.7, 0.74], [13.8, 0.96], [16.2, 0.99], [18.5, 0.97], [19.4, 0.76], [20.4, 0.78], [21.4, 0.98], [24.4, 1.01], [26.4, 0.99], [27.4, 0.72], [28.4, 0.76], [29.8, 0.97], [32.0, 1.02], [33.8, 0.98], [35.6, 0.8], [36.9, 0.5], [42, 0.46]];
const GIRO_Y: C = [[2.9, 0], [3.4, 0], [4.6, -20], [6.0, -9], [7.4, 12], [9.0, 17], [10.4, -6], [11.6, -14], [12.8, 14], [14.4, 9], [16.4, -8], [18.6, -11], [19.8, 0], [20.6, 14], [22.4, 10], [24.6, -7], [26.6, -12], [27.8, 0], [29.0, 10], [31.0, -8], [33.6, -13], [35.6, 6], [37.2, 0], [42, 0]];
const GIRO_X: C = [[2.9, 0], [3.4, 0], [4.6, 12], [6.6, 5], [8.6, 9], [10.4, 3], [11.6, 7], [13.0, 6], [15.6, 3], [18.0, 7], [20.4, 5], [23.0, 3], [26.0, 7], [27.8, 4], [30.0, 6], [33.0, 4], [35.6, 9], [37.2, 14], [42, 10]];
const GIRO_Z: C = [[2.9, 0], [3.4, 0], [4.8, 2.4], [6.6, -1], [8.8, -2], [10.6, 0.6], [12.6, 0], [15.0, -1.2], [18.0, 1.2], [20.4, 0], [23.0, -1.2], [26.4, 1.4], [28.6, 0], [32.0, 1.2], [35.6, 0], [42, 0]];
const SOBE: C = [[2.9, 0], [4.4, -50], [11.6, -72], [27.6, -72], [35.6, -40], [36.9, -250], [42, -262]];

const Palco = () => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const t = f / fps;
  const giro = curva(t, GIRO_Y);
  const viraY = 180 * passo(t, VIRA.flipY[0], VIRA.flipY[1]);
  const lado = passo(t, VIRA.lado[0], VIRA.lado[1]);
  const viraX = 180 * passo(t, VIRA.flipX[0], VIRA.flipX[1]);
  const brilho = 50 - giro * 3.4;
  const abre = passo(t, 2.75, 3.75);
  return (
    <AbsoluteFill style={{ perspective: 2100, clipPath: t < 3.8 ? `circle(${abre * 1250}px at 960px ${455 + abre * 85}px)` : undefined, opacity: interpolate(t, [36.7, 37.9], [1, 0.0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) }}>
      <Interactive.Div name="Câmera" style={{ position: "absolute", inset: 0, transformStyle: "preserve-3d", transform: `translateY(${curva(t, SOBE)}px) rotateX(${curva(t, GIRO_X)}deg) rotateY(${giro}deg) rotateZ(${curva(t, GIRO_Z)}deg) scale3d(${curva(t, ZOOM)}, ${curva(t, ZOOM)}, ${curva(t, ZOOM)}) translate(${960 - curva(t, FOCO_X)}px, ${540 - curva(t, FOCO_Y)}px)` }}>
        <Sequence name="Arrastar" from={Math.round(ENTRA.mesa * fps)} durationInFrames={Math.round(9.5 * fps)} style={{ transformStyle: "preserve-3d", transform: `rotateY(${-viraY}deg)`, visibility: viraY > 90 ? "hidden" : "visible" }}>
          <Tomada nome="mesa" brilho={brilho} />
        </Sequence>
        <Sequence name="Estilos" from={ENTRA.estilos * fps} durationInFrames={Math.round(8.2 * fps)} style={{ transformStyle: "preserve-3d", transform: `translate3d(${-2350 * lado}px, 0, ${-500 * Math.sin(lado * Math.PI)}px) rotateY(${180 - viraY - 50 * lado}deg)`, visibility: viraY < 90 ? "hidden" : "visible" }}>
          <Tomada nome="estilos" painel={[1240, 120]} brilho={brilho} />
        </Sequence>
        <Sequence name="Vidro" from={Math.round(ENTRA.vidro * fps)} durationInFrames={Math.round(8.6 * fps)} style={{ transformStyle: "preserve-3d", transform: `translate3d(${2350 * (1 - lado)}px, 0, ${-500 * Math.sin(lado * Math.PI)}px) rotateY(${50 * (1 - lado)}deg) rotateX(${viraX}deg)`, visibility: viraX > 90 ? "hidden" : "visible" }}>
          <Tomada nome="vidro" painel={[1240, 135]} brilho={brilho} />
        </Sequence>
        <Sequence name="Temas" from={ENTRA.vista * fps} durationInFrames={Math.round(10 * fps)} style={{ transformStyle: "preserve-3d", transform: `rotateX(${viraX - 180}deg)`, visibility: viraX < 90 ? "hidden" : "visible" }}>
          <Tomada nome="vista" painel={[1240, 135]} brilho={brilho} />
        </Sequence>
      </Interactive.Div>
    </AbsoluteFill>
  );
};

/** A gota cai, respinga e vira a janela por onde a câmera entra. */
const Abertura = () => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const t = f / fps;
  const queda = interpolate(t, [0.1, 0.62], [-420, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.in(Easing.quad) });
  const u = Math.max(0, t - 0.62);
  const mola = Math.exp(-5.2 * u) * Math.cos(17 * u) * (t > 0.62 ? 0.32 : 0);
  const some = interpolate(t, [2.55, 2.95], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  return (
    <AbsoluteFill style={{ fontFamily: FONTE, color: "#fff", alignItems: "center" }}>
      {[0, 0.13, 0.26].map((d) => (
        <Interactive.Div key={d} name="Onda" style={{ position: "absolute", left: 960 - 500, top: 455 - 500, width: 1000, height: 1000, borderRadius: 500, border: "2px solid rgba(255,255,255,.7)", scale: interpolate(t - 0.62 - d, [0, 1.3], [0.12, 1.25], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.out(Easing.cubic) }), opacity: interpolate(t - 0.62 - d, [0, 0.05, 1.3], [0, 0.55, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) }} />
      ))}
      <Interactive.Div name="Ícone" style={{ position: "absolute", left: 960 - 130, top: 455 - 130, translate: `0px ${queda}px`, transform: `scale(${1 + mola + some * 0.5}, ${1 - mola + some * 0.5})`, transformOrigin: "50% 80%", opacity: interpolate(t, [0.1, 0.2], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) * (1 - some) }}>
        <Img src={staticFile("icone.png")} style={{ width: 260, height: 260 }} />
      </Interactive.Div>
      <Interactive.Div name="Nome" style={{ position: "absolute", top: 622, display: "flex", fontSize: 150, fontWeight: 700, letterSpacing: "-0.045em", lineHeight: 1.1, opacity: 1 - some }}>
        {"Gota".split("").map((l, i) => (
          <span key={i} style={{ overflow: "hidden", padding: "0 0.05em 0.12em", margin: "0 -0.05em" }}>
            <span style={{ display: "inline-block", translate: `0px ${interpolate(t - 0.7 - i * 0.055, [0, 0.7], [115, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.bezier(0.16, 1, 0.3, 1) })}%` }}>{l}</span>
          </span>
        ))}
      </Interactive.Div>
      <Interactive.Div name="Frase" style={{ position: "absolute", top: 800, fontSize: 38, color: "rgba(255,255,255,.76)", opacity: interpolate(t, [1.15, 1.6], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) * (1 - some) }}>Widgets de vidro para o Windows.</Interactive.Div>
    </AbsoluteFill>
  );
};

const Fecho = () => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const t = f / fps;
  return (
    <AbsoluteFill style={{ fontFamily: FONTE, color: "#fff", alignItems: "center" }}>
      <Interactive.Div name="Ícone final" style={{ position: "absolute", top: 270, scale: interpolate(t, [0.5, 1.5], [0.7, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.spring({ damping: 15 }) }), opacity: interpolate(t, [0.5, 0.95], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) }}>
        <Img src={staticFile("icone.png")} style={{ width: 230, height: 230 }} />
      </Interactive.Div>
      <Interactive.Div name="Chamada" style={{ position: "absolute", top: 530, display: "flex", gap: "0.24em", fontSize: 112, fontWeight: 680, letterSpacing: "-0.04em", lineHeight: 1.15 }}>
        {"Sua tela, de vidro.".split(" ").map((p, i) => (
          <span key={i} style={{ overflow: "hidden", padding: "0 0.05em 0.14em", margin: "0 -0.05em" }}>
            <span style={{ display: "inline-block", translate: `0px ${interpolate(t - 0.85 - i * 0.07, [0, 0.75], [115, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.bezier(0.16, 1, 0.3, 1) })}%` }}>{p}</span>
          </span>
        ))}
      </Interactive.Div>
      <Interactive.Div name="Dados" style={{ position: "absolute", top: 690, fontSize: 38, color: "rgba(255,255,255,.76)", opacity: interpolate(t, [1.6, 2.1], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) }}>Gota. Feito em Rust, com 0,9 MB.</Interactive.Div>
    </AbsoluteFill>
  );
};

const Fundo = () => {
  const t = useCurrentFrame() / 60;
  return <AbsoluteFill style={{ background: `radial-gradient(1500px 900px at ${50 + 14 * Math.sin(t * 0.32)}% ${-8 + 8 * Math.cos(t * 0.27)}%, #303032 0%, #161617 46%, #070708 100%)` }} />;
};

const TITULOS: [number, number, string, string?][] = [
  [4.0, 7.0, "Arraste. O vidro se funde.", "Os widgets se juntam como gotas de água."],
  [7.6, 10.9, "Solte. Ele encaixa.", "Com peso, embalo e bolhas."],
  [13.0, 15.8, "Três relógios."],
  [16.2, 19.3, "Três players.", "Tocando o que já está tocando no seu PC."],
  [20.4, 22.9, "Mais redondo. Mais quadrado."],
  [23.1, 25.0, "Opaco ou transparente."],
  [25.2, 27.3, "Refração de verdade."],
  [28.6, 30.7, "Dois temas. Um clique.", "Liquid Glass e Windows Vista."],
  [30.9, 34.9, "Só o que você quer ver.", "Mostre ou esconda cada widget."],
];

export const Demo = () => {
  const { fps } = useVideoConfig();
  return (
    <AbsoluteFill style={{ background: "#070708" }}>
      <Fundo />
      <Sequence name="Abertura" durationInFrames={3.2 * fps}><Abertura /></Sequence>
      <Palco />
      {TITULOS.map(([de, ate, texto, apoio]) => (
        <Sequence key={texto} name={texto} from={Math.round(de * fps)} durationInFrames={Math.round((ate - de) * fps)}><Titulo texto={texto} apoio={apoio} /></Sequence>
      ))}
      <Sequence name="Fecho" from={ENTRA.fecho * fps}><Fecho /></Sequence>
      <Audio name="Trilha" src={staticFile("trilha.wav")} />
    </AbsoluteFill>
  );
};
