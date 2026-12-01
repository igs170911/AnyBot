import { useEvents } from "../events";

export function ReconnectBar() {
  const { link } = useEvents();
  if (link !== "reconnecting") return null;
  return (
    <div className="reconnect" role="status">
      重新連線中…
    </div>
  );
}
