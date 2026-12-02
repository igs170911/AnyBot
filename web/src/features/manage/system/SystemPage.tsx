import { Diagnostics } from "./Diagnostics";
import { HttpsCard } from "./HttpsCard";
import { LanguageCard } from "./LanguageCard";
import { SandboxCard } from "./SandboxCard";
import { ThemeCard } from "./ThemeCard";

export function SystemPage() {
  return (
    <>
      <ThemeCard />
      <LanguageCard />
      <HttpsCard />
      <SandboxCard />
      <Diagnostics />
    </>
  );
}
