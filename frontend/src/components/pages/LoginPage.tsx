import LoginForm from "@/components/organisms/auth/LoginForm";
import LegalFooterLinks from "@/components/molecules/LegalFooterLinks";
import { Card, CardContent } from "../ui/card";

function LoginPage() {
  return (
    <div className="flex min-h-svh flex-col items-center justify-center bg-background w-full h-full px-4 py-8">
      <Card className="w-full max-w-md border-none shadow-lg">
        <CardContent className="p-6">
          <LoginForm />
        </CardContent>
      </Card>
      <LegalFooterLinks />
    </div>
  );
}

export default LoginPage;
