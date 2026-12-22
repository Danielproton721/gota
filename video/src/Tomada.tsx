import { Video } from "@remotion/media";
import { AbsoluteFill, Interactive, interpolate, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import trilhas from "./trilhas.json";
import { passo } from "./tempo";

type Ponto = [number, number, number];
const PAINEL_L = 512.67;
const PAINEL_A = 810;
const FRENTE = 70;

const Cursor = ({ trilha, painel }: { trilha: Ponto[]; painel?: [number, number] }) => {
  const f = Math.min(useCurrentFrame(), trilha.length - 1);
  const [x, y, baixo] = trilha[Math.max(0, f)];
  // sobre o painel, o cursor sobe para o mesmo plano dele e continua acertando os botões
  const fora = painel ? Math.hypot(Math.max(painel[0] - x, 0, x - painel[0] - PAINEL_L), Math.max(painel[1] - y, 0, y - painel[1] - PAINEL_A)) : 999;
  const z = 3 + FRENTE * (1 - passo(fora, 0, 160));
  let desde = 99;
  for (let k = 0; k < 34; k++) if (f - k > 0 && trilha[f - k][2] && !trilha[f - k - 1][2]) { desde = k; break; }
  const centro = desde < 99 ? trilha[f - desde] : trilha[0];
  return (
    <>
      {desde < 34 ? (
        <Interactive.Div name="Toque" style={{ position: "absolute", left: centro[0] - 40, top: centro[1] - 40, width: 80, height: 80, borderRadius: 40, border: "3px solid #fff", transform: `translateZ(${z}px) scale(${interpolate(desde, [0, 33], [0.25, 1.15], { extrapolateRight: "clamp" })})`, opacity: interpolate(desde, [0, 6, 33], [0, 0.75, 0], { extrapolateRight: "clamp" }) }} />
      ) : null}
      <Interactive.Div name="Cursor" style={{ position: "absolute", left: x, top: y, width: 42, height: 60, transformOrigin: "3px 2px", transform: `translateZ(${z + 1}px) scale(${baixo ? 0.86 : 1})`, filter: "drop-shadow(0 5px 7px rgba(0,0,0,.5))", opacity: 1 - passo(y, 1000, 1055) }}>
        <svg viewBox="0 0 21 30" width={42} height={60} style={{ marginLeft: -4, marginTop: -4 }}>
          <path d="M2 2v20.6l4.9-4.6 3.2 7.6 3.9-1.7-3.2-7.4h6.8z" fill="#fff" stroke="#111" strokeWidth={1.5} strokeLinejoin="round" />
        </svg>
      </Interactive.Div>
    </>
  );
};

/** Uma tomada do app filmada de verdade; o painel de ajustes flutua na frente da tela. */
export const Tomada = ({ nome, painel, brilho = 0 }: { nome: keyof typeof trilhas; painel?: [number, number]; brilho?: number }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  return (
    <AbsoluteFill style={{ transformStyle: "preserve-3d" }}>
      <AbsoluteFill style={{ borderRadius: 26, overflow: "hidden", background: "#0b0b0c", boxShadow: "0 0 0 11px #070708, 0 0 0 13px rgba(255,255,255,.26), 0 60px 130px 20px rgba(0,0,0,.6)", backfaceVisibility: "hidden" }}>
        <Video name="Área de trabalho" src={staticFile(`${nome}.mp4`)} muted style={{ width: 1920, height: 1080 }} />
        <div style={{ position: "absolute", inset: 0, background: `linear-gradient(105deg, transparent ${brilho - 26}%, rgba(255,255,255,.17) ${brilho - 7}%, rgba(255,255,255,.05) ${brilho}%, transparent ${brilho + 20}%)` }} />
      </AbsoluteFill>
      {painel ? (
        <Interactive.Div name="Painel Personalizar" style={{ position: "absolute", left: painel[0], top: painel[1], width: PAINEL_L, height: PAINEL_A, borderRadius: 39, overflow: "hidden", backfaceVisibility: "hidden", boxShadow: "0 40px 80px rgba(0,0,0,.6), 0 0 0 1px rgba(255,255,255,.13)", transform: `translateZ(${FRENTE * passo(f / fps, 0.05, 0.8)}px)` }}>
          <Video name="Painel" src={staticFile(`${nome}_painel.mp4`)} muted style={{ width: PAINEL_L, height: PAINEL_A }} />
        </Interactive.Div>
      ) : null}
      <Cursor trilha={trilhas[nome] as Ponto[]} painel={painel} />
    </AbsoluteFill>
  );
};
