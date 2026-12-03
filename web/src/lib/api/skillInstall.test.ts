import { describe, expect, it } from "vitest";
import { fakeApi } from "../fakeApi.testutil";
import { skillInstallApi } from "./skillInstall";

const card = { id: 1 };

describe("skillInstallApi", () => {
  it("a_folder_goes_up_as_base64_with_each_files_path", async () => {
    const api = fakeApi({ "POST /skills/pending/folder": card });
    const f = new File(["hi"], "SKILL.md");
    Object.defineProperty(f, "webkitRelativePath", { value: "dir/SKILL.md" });
    await skillInstallApi.stageSkillFolder([f, new File(["x"], "b.txt")]);
    expect(api.calls[0]?.body).toEqual({
      files: [
        { path: "dir/SKILL.md", data: btoa("hi") },
        { path: "b.txt", data: btoa("x") },
      ],
    });
  });

  it("the_other_calls_use_their_own_routes", async () => {
    const api = fakeApi({
      "POST /skills/pending/zip": card,
      "POST /skills/pending/github": card,
      "POST /skills/pending/market": card,
      "GET /skills/pending/:id/file": { path: "a", text: "t" },
      "GET /skills/pending/:id": card,
      "PUT /skills/pending/:id/md": card,
      "POST /skills/pending/:id/install": { id: 2 },
      "DELETE /skills/pending/:id": { id: 1 },
      "GET /skills/market": { skills: [{ key: "k" }] },
      "POST /skills/market/refresh": { skills: [] },
    });
    await skillInstallApi.stageSkillZip(new File(["z"], "s.zip"));
    await skillInstallApi.stageSkillRemote("o/r/p");
    await skillInstallApi.stageSkillMarket("k");
    await skillInstallApi.pendingSkillFile(1, "a b");
    await skillInstallApi.pendingSkill(1);
    await skillInstallApi.editPendingSkillMd(1, "md");
    await skillInstallApi.installSkill(1);
    await skillInstallApi.cancelSkill(1);
    expect(await skillInstallApi.skillMarket()).toEqual([{ key: "k" }]);
    expect(await skillInstallApi.refreshSkillMarket()).toEqual([]);
    expect(
      api
        .called("GET /skills/pending/:id/file")[0]
        ?.url.searchParams.get("path"),
    ).toBe("a b");
    expect(api.calls).toHaveLength(10);
  });
});
