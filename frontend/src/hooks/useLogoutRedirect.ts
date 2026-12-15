import { useEffect } from "react";
import { useSearchParams } from "next/navigation";
import { useClerk } from "@clerk/nextjs";

const REDIRECT_DELAY_MS = 1200;

/** Beendet die Clerk-Session und hält kurz auf dieser Seite, damit der User sieht, warum er nach /login geschickt wird, statt einer sofortigen, stillen Weiterleitung (#145). */
export function useLogoutRedirect() {
  const { signOut } = useClerk();
  const searchParams = useSearchParams();
  const expired = searchParams.get("reason") === "expired";

  useEffect(() => {
    const timer = setTimeout(
      () => void signOut({ redirectUrl: "/login" }),
      REDIRECT_DELAY_MS,
    );
    return () => clearTimeout(timer);
  }, [signOut]);

  return {
    title: expired ? "Sitzung abgelaufen" : "Abmeldung läuft…",
    description: "Du wirst weitergeleitet.",
  };
}
