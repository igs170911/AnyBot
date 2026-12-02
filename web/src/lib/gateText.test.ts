import { beforeEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import {
  gateError,
  machineText,
  minutesLeft,
  noteText,
  ruleName,
  targetShown,
  targetStored,
  whatText,
} from "./gateText";

describe("gate text", () => {
  beforeEach(() => setLang("zh-TW"));

  it("shows and stores the work folder token in both languages", () => {
    expect(targetShown("{workdir}/**")).toBe("{工作資料夾}/**");
    expect(targetStored("{工作資料夾}/**")).toBe("{workdir}/**");
    setLang("en");
    expect(targetShown("{workdir}/**")).toBe("{workfolder}/**");
    expect(targetStored("{workfolder}/** ")).toBe("{workdir}/**");
    // a rule written in the other language still saves right
    expect(targetStored("{工作資料夾}/a")).toBe("{workdir}/a");
  });

  it("names rules, machines and built-in notes", () => {
    expect(whatText("file", "*")).toBe("檔案・全部");
    expect(
      ruleName({ category: "command", action: "run", target: "git commit" }),
    ).toBe("指令・執行 git commit");
    expect(machineText("*")).toBe("全部機器");
    expect(machineText("m2")).toBe("m2");
    expect(noteText("@private")).toBe("私密檔案");
    expect(noteText("@nope")).toBe("@nope");
    expect(noteText("my own")).toBe("my own");
    setLang("en");
    expect(noteText("@private")).toBe("Private files");
  });

  it("turns server error codes into words", () => {
    expect(gateError("gate:bad_target")).toBe("對象不能空白，也不能太長");
    expect(gateError("gate:attachment_blocked:*.pem")).toContain("*.pem");
    expect(gateError("連不上伺服器")).toBe("連不上伺服器");
    expect(gateError("gate:brand_new")).toContain("gate:brand_new");
  });

  it("counts minutes left, rounded up", () => {
    expect(minutesLeft(60_000 * 30, 0)).toBe(30);
    expect(minutesLeft(60_000 * 30 - 1, 0)).toBe(30);
    expect(minutesLeft(10, 0)).toBe(1);
    expect(minutesLeft(0, 5000)).toBe(1);
  });
});
