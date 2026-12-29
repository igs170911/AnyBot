import type { screens as zh } from "../zh/errScreens";

export const screens: typeof zh = {
  screen_not_taken: "Take over first",
  screen_input: "That input could not be sent to the screen",
  screen_stops_sharing:
    "Not pressed: that button stops the screen sharing and would cut this view off",
  screen_none: "This machine cannot operate its screen right now",
  screen_stream: "The live picture could not start: {why}",
  show_host_only: "You can only show a job on the host's own screen or browser",
  show_no_browser: "No browser can be started here to show the job in",
  show_gone: "This showing is gone; please show it again",
  show_empty: "No step is left, so there is nothing to learn",
  show_no_model:
    "The Bot's model did not answer. Your steps are kept, so you can try again: {why}",
  show_no_draft:
    "The Bot's model did not write a skill. Your steps are kept, so you can try again",
};
