import { Diagnostics } from "./Diagnostics";
import { HttpsCard } from "./HttpsCard";
import { ThemeCard } from "./ThemeCard";

export function SystemPage() {
  return (
    <>
      <ThemeCard />
      <HttpsCard />
      <Diagnostics />
    </>
  );
}
