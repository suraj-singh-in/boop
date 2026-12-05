import type { DeepPartial, Messages } from "../en";

/** Hindi text for: recording player, transcript segments. English until translated (T-116). */
export const hi14 = {
  recording: {
    play: "Play",
    pause: "Pause",
    seek: "Seek",
    speed: "Playback speed {rate}×",
    position: "{current} of {total}",
  },
  transcript: {
    segmentsTitle: "Segments",
    hideSegmentsBlock: "Hide segments",
  },
} satisfies DeepPartial<Messages>;
