import {
  createContext,
  useContext,
  useState,
  useEffect,
  useCallback,
  type ReactNode,
} from "react";
import { useAuth as useClerkAuth } from "@clerk/nextjs";
import {
  getCurrentUser,
  logout as logoutService,
} from "../services/authService";
import { setTokenProvider } from "../services/api";
import type { UserResponse } from "../types/auth";

type AuthContextValue = {
  user: UserResponse | null;
  isAuthenticated: boolean;
  isLoading: boolean;
  /** Gesetzt, wenn Clerk angemeldet ist, das Backend den User aber ablehnt (z.B. nicht erreichbar, E-Mail nicht verifiziert). */
  error: string | null;
  logout: () => void;
  updateUser: (user: UserResponse) => void;
};

const AuthContext = createContext<AuthContextValue | undefined>(undefined);

/** Die Anmeldung läuft über Clerk; das Backend kennt den User erst über `GET /auth/me` (legt ihn beim ersten Login an). */
export function AuthProvider({ children }: { children: ReactNode }) {
  const { isLoaded, isSignedIn, getToken } = useClerkAuth();
  const [user, setUser] = useState<UserResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Muss vor dem /auth/me-Effect unten stehen: Effects laufen in
  // Deklarationsreihenfolge, der erste Request braucht schon das Token.
  useEffect(() => {
    setTokenProvider(() => getToken());
    return () => setTokenProvider(null);
  }, [getToken]);

  useEffect(() => {
    if (!isSignedIn) return;
    let cancelled = false;
    getCurrentUser()
      .then((currentUser) => {
        if (cancelled) return;
        setUser(currentUser);
        setError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(
          err instanceof Error ? err.message : "Anmeldung fehlgeschlagen",
        );
      });
    return () => {
      cancelled = true;
    };
  }, [isSignedIn]);

  // Kein setUser(null) beim Abmelden: logoutService() lädt /logout hart neu und
  // baut den ganzen React-Baum (inkl. dieses States) ohnehin neu auf; ein
  // lokales Zurücksetzen würde nur kurz einen zweiten Spinner zeigen.
  const logout = useCallback(() => {
    logoutService();
  }, []);

  const updateUser = useCallback((updated: UserResponse) => {
    setUser(updated);
  }, []);

  const signedInUser = isSignedIn ? user : null;
  const value: AuthContextValue = {
    user: signedInUser,
    isAuthenticated: !!signedInUser,
    isLoading: !isLoaded || (!!isSignedIn && !signedInUser && !error),
    error: isSignedIn ? error : null,
    logout,
    updateUser,
  };

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const context = useContext(AuthContext);
  if (context === undefined) {
    throw new Error("useAuth must be used within an AuthProvider");
  }
  return context;
}
