import { SignIn } from "@clerk/nextjs";
import LegalFooterLinks from "@/components/molecules/LegalFooterLinks";

/** Anmeldung über Clerks vorgefertigte Komponente. Das Theme (`shadcn`) kommt aus dem ClerkProvider und folgt dem Hell/Dunkel-Modus der App. */
function LoginPage() {
  return (
    <div className="flex min-h-svh flex-col items-center justify-center w-full h-full px-4 py-8">
      <SignIn routing="hash" />
      <LegalFooterLinks />
    </div>
  );
}

export default LoginPage;
