import { Composition } from "remotion";
import { Demo } from "./Demo";

export const Raiz = () => <Composition id="Demo" component={Demo} width={1920} height={1080} fps={60} durationInFrames={2520} />;
