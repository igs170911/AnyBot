import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { api, type Bot, type Provider } from "../../lib/api";
import type { Now } from "../../lib/api/now";
import { waitingCount } from "../../lib/nowStore";
import { Card, Column } from "./Column";
import { begin, putBack } from "./moves";
import {
  type DrawRow,
  FlowItem,
  RecentRow,
  RunningRow,
  TodoRow,
  WaitingItem,
} from "./NowRows";

/**
 * All work in three columns: not begun, being done, waiting for the person. Only the first move is
 * the person's; the rest follows from what the Bot does. In a narrow window the same three stand
 * one under the other, what waits for the person first.
 */
export function Board(props: {
  data: Now;
  bots: Bot[];
  now: number;
  draw: DrawRow;
  /** Only the work in this project folder. */
  project: string | null;
  wide: boolean;
}) {
  const t = useT();
  const { bots, now, draw, project, wide } = props;
  const [providers, setProviders] = useState<Provider[]>([]);
  // a failure names the service it came from
  const broken = props.data.recent.some((r) => r.error);
  useEffect(() => {
    if (broken)
      api
        .providers()
        .then(setProviders)
        .catch(() => {});
  }, [broken]);
  const here = <T extends { project: string | null }>(list: T[]) =>
    project === null ? list : list.filter((w) => w.project === project);
  const data: Now = {
    todo: here(props.data.todo),
    waiting: here(props.data.waiting),
    // a workflow is in no project
    flows: project === null ? props.data.flows : [],
    running: here(props.data.running),
    recent: here(props.data.recent),
  };
  const waits = waitingCount(data);
  const todo = (
    <Column
      key="todo"
      title={t("now.todoList")}
      wide={wide}
      none={t("now.noTodo")}
      empty={data.todo.length === 0}
      takes="text/anybot-running"
      onTake={(id) => {
        const item = data.running.find((w) => w.thread_id === id);
        if (item) void putBack(item);
      }}
    >
      {data.todo.map((w) => (
        <Card
          key={w.thread_id}
          id={w.thread_id}
          drag={wide ? "text/anybot-todo" : undefined}
        >
          <TodoRow item={w} bots={bots} wide={wide} />
        </Card>
      ))}
    </Column>
  );
  const running = (
    <Column
      key="running"
      title={t("now.running")}
      wide={wide}
      none={t("now.noRunning")}
      empty={data.running.length === 0}
      takes="text/anybot-todo"
      onTake={(id) => {
        const item = data.todo.find((w) => w.thread_id === id);
        if (item) void begin(item);
      }}
    >
      {data.running.map((w) => (
        <Card
          key={w.thread_id}
          id={w.thread_id}
          drag={wide ? "text/anybot-running" : undefined}
        >
          <RunningRow item={w} bots={bots} now={now} />
        </Card>
      ))}
    </Column>
  );
  const yours = (
    <Column
      key="yours"
      title={t("now.waiting")}
      wide={wide}
      none={t("now.noWaiting")}
      empty={waits + data.recent.length === 0}
      attention={waits > 0}
      action={<a href="#/activity">{t("now.all")}</a>}
    >
      {data.waiting.map((w) => (
        <Card key={w.thread_id} id={w.thread_id}>
          <WaitingItem item={w} bots={bots} now={now} draw={draw} />
        </Card>
      ))}
      {data.flows.map((f) => (
        <Card key={`flow-${f.run_id}`} id={f.run_id}>
          <FlowItem item={f} now={now} />
        </Card>
      ))}
      {data.recent.map((w) => (
        <Card key={w.thread_id} id={w.thread_id}>
          <RecentRow item={w} bots={bots} now={now} providers={providers} />
        </Card>
      ))}
    </Column>
  );
  return wide ? (
    <div className="now-board">{[todo, running, yours]}</div>
  ) : (
    [yours, running, todo]
  );
}
