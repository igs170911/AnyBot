import type { ReactNode } from "react";
import { closeLive } from "../../lib/liveStore";
import { Drawer } from "../../ui/Drawer";
import { Page } from "../../ui/Page";

/**
 * Where a picture of the Bot is shown: the wide drawer beside the chat, or (`standalone`) a page of its
 * own in a window for the second screen. The picture and what is done on it are the same in both.
 */
export function Frame({
  title,
  tools,
  foot,
  standalone,
  children,
}: {
  title: string;
  tools?: ReactNode;
  foot?: ReactNode;
  standalone?: boolean;
  children: ReactNode;
}) {
  if (standalone) {
    return (
      <Page kind="full" title={title} actions={tools}>
        {children}
        {foot ? <div className="live-foot">{foot}</div> : null}
      </Page>
    );
  }
  return (
    <Drawer
      title={title}
      size="wide"
      tools={tools}
      onClose={closeLive}
      foot={foot}
    >
      {children}
    </Drawer>
  );
}
