import { SignIn } from "@clerk/nextjs";
import LegalFooterLinks from "@/components/molecules/LegalFooterLinks";

/** Anmeldung (nur Google) über Clerks vorgefertigte Komponente, im Theme der App gestaltet. */
function LoginPage() {
  return (
    <div className="flex min-h-svh flex-col items-center justify-center w-full h-full px-4 py-8">
      <SignIn
        routing="hash"
        appearance={{
          variables: {
            colorPrimary: "var(--primary)",
            colorBackground: "var(--card)",
            colorForeground: "var(--card-foreground)",
            borderRadius: "var(--radius)",
          },
        }}
      />
      <LegalFooterLinks />
    </div>
  );
}

export default LoginPage;
