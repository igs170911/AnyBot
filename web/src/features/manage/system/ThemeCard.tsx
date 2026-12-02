import { useEffect, useState } from "react";
import { api } from "../../../lib/api";
import {
  applyTheme,
  isThemeChoice,
  type ThemeChoice,
} from "../../../theme/theme";
import { Segmented } from "../../../ui/Segmented";
import { saving } from "../../../ui/toastStore";

const KEY = "appearance.theme";
const OPTIONS: { value: ThemeChoice; label: string }[] = [
  { value: "light", label: "淺色" },
  { value: "dark", label: "深色" },
  { value: "system", label: "跟系統" },
];

export function ThemeCard() {
  const [value, setValue] = useState<ThemeChoice | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .getSetting(KEY)
      .then((r) => setValue(isThemeChoice(r.value) ? r.value : "system"))
      .catch(() => setError("讀不到設定"));
  }, []);

  async function choose(next: ThemeChoice) {
    const before = value;
    setValue(next);
    applyTheme(next);
    const saved = await saving(() => api.putSetting(KEY, next));
    if (saved === undefined) {
      setValue(before);
      if (before) applyTheme(before);
    }
  }

  return (
    <section className="card">
      <h3>外觀</h3>
      <div className="row">
        <span>主題</span>
        {value && (
          <Segmented
            label="主題"
            value={value}
            options={OPTIONS}
            onChange={choose}
          />
        )}
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
