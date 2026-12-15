"use client";

import { useEffect, type ReactNode } from "react";
import { useRouter } from "next/navigation";
import { useAuth } from "@/contexts/AuthContext";
import { Spinner } from "@/components/ui/spinner";
import AuthStatusCard from "@/components/molecules/auth/AuthStatusCard";

type ProtectedRouteProps = {
  children: ReactNode;
};

/** Wraps a route that requires auth: shows a loading state during the initial check (avoids a login-page flash for already-logged-in users), redirects to /login if unauthenticated, otherwise renders children. */
function ProtectedRoute({ children }: ProtectedRouteProps) {
  const { isAuthenticated, isLoading, error, logout } = useAuth();
  const router = useRouter();

  useEffect(() => {
    if (!isLoading && !isAuthenticated && !error) {
      router.replace("/login");
    }
  }, [isLoading, isAuthenticated, error, router]);

  // Bei Clerk angemeldet, vom Backend aber abgelehnt: nicht nach /login schicken
  // (Clerk würde direkt zurückleiten, Endlosschleife), sondern Grund zeigen.
  if (error) {
    return (
      <AuthStatusCard
        status="error"
        title="Anmeldung fehlgeschlagen"
        description={error}
        action={{ label: "Abmelden", onClick: logout }}
      />
    );
  }

  if (isLoading || !isAuthenticated) {
    return (
      <div className="flex min-h-screen items-center justify-center">
        <Spinner className="size-8 text-primary" />
      </div>
    );
  }

  return <>{children}</>;
}

export default ProtectedRoute;
