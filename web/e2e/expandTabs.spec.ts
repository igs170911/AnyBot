import { test } from "@playwright/test";
import { registerTabListCases } from "./toolbarHelpers";

/** 全部展開 for the Bot's browser tab list (its own file: expand.spec.ts is at the file-length limit). */
registerTabListCases(test);
