/** What a widget may ask the chat to do; without a provider (history, other pages) it can do nothing. */
import { createContext, useContext } from "react";

export type WidgetActionsValue = { send: (text: string) => void };

export const WidgetActions = createContext<WidgetActionsValue | null>(null);

export function useWidgetActions(): WidgetActionsValue | null {
  return useContext(WidgetActions);
}
