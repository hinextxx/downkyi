import type { MotionSpec } from "nsh";

export const controlFeedback = "transition-colors duration-120 ease-out motion-reduce:transition-none";
export const panelEnter: MotionSpec = {
  duration: 180, easing: "easeOut",
  keyframes: { opacity: [0, 1], translateY: [4, 0] },
};
export const menuEnter: MotionSpec = {
  duration: 180, easing: "easeOut",
  keyframes: { opacity: [0, 1], scale: [0.98, 1] },
};
