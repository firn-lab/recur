import { Field, FieldGroup } from "@/components/ui/field";
import GoogleLoginButton from "../../atoms/GoogleLoginButton";
import GitHubLoginButton from "../../atoms/GitHubLoginButton";

function LoginForm() {
  return (
    <FieldGroup>
      <div className="flex flex-col items-center gap-1 text-center">
        <h1 className="text-2xl font-bold">Willkommen bei Recur</h1>
        <p className="text-sm text-balance text-muted-foreground">
          Melde dich an, um loszulegen
        </p>
      </div>
      <Field>
        <GoogleLoginButton />
        <GitHubLoginButton />
      </Field>
    </FieldGroup>
  );
}

export default LoginForm;
