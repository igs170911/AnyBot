import { Diagnostics } from "./Diagnostics";
import { FilesCard } from "./FilesCard";
import { HttpsCard } from "./HttpsCard";
import { LanguageCard } from "./LanguageCard";
import { ThemeCard } from "./ThemeCard";

export function SystemPage() {
  return (
    <>
      <ThemeCard />
      <LanguageCard />
      <HttpsCard />
      <FilesCard />
      <Diagnostics />
    </>
  );
}
