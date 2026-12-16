import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import fc from "fast-check";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { stubBrowser } from "../../lib/chatKit.testutil";
import type { StepLine } from "../../lib/chatTypes";
import { EDITED_LIMIT, editedFiles, inWorkDir } from "./editedFiles";
import { FileCards } from "./FileCards";

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
});
afterEach(() => {
  cleanup();
  restore();
  vi.unstubAllGlobals();
});

const edit = (path: unknown, created = false, state = "done"): StepLine =>
  ({
    id: `e${Math.random()}`,
    name: "edit_file",
    args: {},
    state,
    result: null,
    duration_ms: 1,
    seq: 1,
    detail: {
      kind: "diff",
      path,
      created,
      added: 1,
      removed: 0,
      diff: "",
      cut: false,
    },
  }) as unknown as StepLine;
const sendFile = (path: string): StepLine =>
  ({
    id: "s",
    name: "send_file",
    args: { path },
    state: "done",
    result: null,
    duration_ms: 1,
    seq: 2,
    detail: {
      kind: "file",
      file: {
        id: "f1",
        name: "x",
        bytes: 1,
        mime: "text/plain",
        kind: "code",
        sha256: "abcdef0123456789",
      },
    },
  }) as unknown as StepLine;

describe("editedFiles", () => {
  it("one_card_per_file_and_any_create_makes_it_new", () => {
    const got = editedFiles([
      edit("a.md", true),
      edit("b.md"),
      edit("a.md"),
      edit("./b.md"),
    ]);
    expect(got).toEqual([
      { path: "a.md", created: true },
      { path: "b.md", created: false },
    ]);
  });

  it("only_finished_edits_inside_the_work_folder_count", () => {
    expect(
      editedFiles([
        edit("a.md", false, "running"),
        edit("/etc/x"),
        edit("../x"),
        edit("C:\\x"),
        edit("."),
        edit(undefined),
      ]),
    ).toEqual([]);
    expect(editedFiles(undefined)).toEqual([]);
  });

  it("a_file_also_sent_keeps_only_the_send_file_card", () => {
    expect(
      editedFiles([edit("a.md", true), edit("b.md"), sendFile("./a.md")]),
    ).toEqual([{ path: "b.md", created: false }]);
    // an absolute send_file path cannot be compared, so nothing is dropped
    expect(editedFiles([edit("a.md"), sendFile("/home/x/a.md")])).toHaveLength(
      1,
    );
  });

  it("any_list_gives_unique_paths_and_created_if_any_was", () => {
    const path = fc.constantFrom("a", "b/c", "./a", "d.md", "/abs", "../up");
    fc.assert(
      fc.property(fc.array(fc.tuple(path, fc.boolean())), (xs) => {
        const got = editedFiles(xs.map(([p, c]) => edit(p, c)));
        const paths = got.map((g) => g.path);
        expect(new Set(paths).size).toBe(paths.length);
        for (const g of got) {
          const any = xs.some(([p, c]) => inWorkDir(p) === g.path && c);
          expect(g.created).toBe(any);
        }
        const want = new Set(xs.map(([p]) => inWorkDir(p)).filter(Boolean));
        expect(paths.length).toBe(want.size);
      }),
    );
  });
});

describe("EditedCards", () => {
  it("shows_new_and_changed_and_opens_a_preview_with_a_download_link", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string, init?: RequestInit) =>
        init?.method === "HEAD"
          ? new Response(null, { headers: { "content-length": "5" } })
          : new Response(`hello ${url}`),
      ),
    );
    const { container } = render(
      <FileCards botId={7} steps={[edit("a.md", true), edit("d/b.md")]} />,
    );
    expect(screen.getByText(t("outputs.edited.created"))).not.toBeNull();
    expect(
      screen.getByText(`${t("outputs.edited.changed")} · d`),
    ).not.toBeNull();
    const dl = container.querySelector("a.fc-dl") as HTMLAnchorElement;
    expect(dl.getAttribute("href")).toContain(
      "/api/workdir/file?bot=7&path=a.md&download=1",
    );
    fireEvent.click(screen.getByLabelText("a.md"));
    await waitFor(() => expect(screen.getByRole("dialog")).not.toBeNull(), {
      timeout: 5000,
    });
  });

  it("a_file_that_is_gone_says_so_instead_of_opening", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response("no", { status: 404 })),
    );
    render(<FileCards botId={7} steps={[edit("a.md", true)]} />);
    fireEvent.click(screen.getByLabelText("a.md"));
    await waitFor(() =>
      expect(screen.getByText(t("outputs.edited.gone"))).not.toBeNull(),
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("no_bot_or_no_path_gives_no_edit_cards", () => {
    const { container } = render(<FileCards steps={[edit("a.md", true)]} />);
    expect(container.querySelector(".fc")).toBeNull();
  });

  it("many_files_fold_behind_a_more_button", () => {
    const steps = Array.from({ length: EDITED_LIMIT + 3 }, (_, i) =>
      edit(`f${i}.md`, true),
    );
    const { container } = render(<FileCards botId={1} steps={steps} />);
    expect(container.querySelectorAll(".fc")).toHaveLength(EDITED_LIMIT);
    fireEvent.click(screen.getByText(t("outputs.edited.more", { n: 3 })));
    expect(container.querySelectorAll(".fc")).toHaveLength(EDITED_LIMIT + 3);
    fireEvent.click(screen.getByText(t("outputs.edited.less")));
    expect(container.querySelectorAll(".fc")).toHaveLength(EDITED_LIMIT);
  });
});
