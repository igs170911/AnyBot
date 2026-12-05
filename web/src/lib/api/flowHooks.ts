import { request } from "../request";

/** The address to call and the password to send with it (wiki 18 FR-wf-4). */
export type FlowHook = { url: string; token: string };

/** `/api/flows/{id}/hook`: a workflow's webhook. */
export const flowHooksApi = {
  /** The address and password; the password is made the first time. */
  hook: (id: number) => request<FlowHook>("GET", `/flows/${id}/hook`),
  /** 「換一組」: a new password; the old one stops working. */
  renewHook: (id: number) => request<FlowHook>("POST", `/flows/${id}/hook`, {}),
};
