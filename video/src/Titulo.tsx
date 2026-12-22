import { AbsoluteFill, Easing, Interactive, interpolate, useCurrentFrame, useVideoConfig } from "remotion";

export const FONTE = "'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif";

/** Título na parte de baixo: cada palavra sobe de trás de uma máscara e todas saem juntas. */
export const Titulo = ({ texto, apoio }: { texto: string; apoio?: string }) => {
  const f = useCurrentFrame();
  const { durationInFrames } = useVideoConfig();
  const saida = interpolate(f, [durationInFrames - 20, durationInFrames - 1], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.bezier(0.5, 0, 0.75, 0) });
  const palavras = texto.split(" ");
  return (
    <AbsoluteFill style={{ opacity: 1 - saida, justifyContent: "flex-end", alignItems: "center", paddingBottom: 62, fontFamily: FONTE, color: "#fff" }}>
      <AbsoluteFill style={{ background: "linear-gradient(to top, rgba(5,5,6,.94) 6%, rgba(5,5,6,.72) 17%, transparent 36%)", opacity: interpolate(f, [0, 24], [0, 1], { extrapolateRight: "clamp" }) }} />
      <Interactive.Div name="Título" style={{ position: "relative", display: "flex", gap: "0.24em", fontSize: 82, fontWeight: 650, letterSpacing: "-0.03em", lineHeight: 1.12, translate: `0px ${saida * -14}px` }}>
        {palavras.map((p, i) => (
          <span key={i} style={{ overflow: "hidden", padding: "0.04em 0.05em 0.14em", margin: "-0.04em -0.05em -0.14em" }}>
            <span style={{ display: "inline-block", translate: `0px ${interpolate(f - i * 4, [0, 36], [112, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.bezier(0.16, 1, 0.3, 1) })}%` }}>{p}</span>
          </span>
        ))}
      </Interactive.Div>
      {apoio ? (
        <Interactive.Div name="Apoio" style={{ position: "relative", marginTop: 6, fontSize: 31, fontWeight: 400, letterSpacing: "-0.005em", color: "rgba(255,255,255,.74)", opacity: interpolate(f, [16, 42], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }) }}>{apoio}</Interactive.Div>
      ) : null}
    </AbsoluteFill>
  );
};
