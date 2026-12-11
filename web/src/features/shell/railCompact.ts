import { createContext, useContext } from "react";

/** The Bot list is so narrow it shows only faces and icons: names move into tooltips. */
export const CompactRail = createContext(false);

export const useCompactRail = () => useContext(CompactRail);
