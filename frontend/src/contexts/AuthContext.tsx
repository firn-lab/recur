import {
  createContext,
  useContext,
  useState,
  useEffect,
  useCallback,
  type ReactNode,
} from "react";
import {
  getCurrentUser,
  logout as logoutService,
} from "../services/authService";
import type { UserResponse } from "../types/auth";

type AuthContextValue = {
  user: UserResponse | null;
  isAuthenticated: boolean;
  isLoading: boolean;
  error: string | null;
  completeOAuthLogin: () => Promise<void>;
  logout: () => void;
  updateUser: (user: UserResponse) => void;
};

const AuthContext = createContext<AuthContextValue | undefined>(undefined);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<UserResponse | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;

    // Der Access-Token liegt in einem HttpOnly-Cookie (#160) und ist per JS
    // nicht lesbar - ob eine Session besteht, kann nur der Server sagen.
    async function bootstrap() {
      try {
        const currentUser = await getCurrentUser();
        if (!cancelled) setUser(currentUser);
      } catch {
        if (!cancelled) setUser(null);
      } finally {
        if (!cancelled) setIsLoading(false);
      }
    }

    bootstrap();
    return () => {
      cancelled = true;
    };
  }, []);

  // Access-Token wurde bereits von exchangeOAuth2Token als HttpOnly-Cookie
  // gesetzt (#160) - hier nur noch den User nachladen.
  const completeOAuthLogin = useCallback(async () => {
    setError(null);
    try {
      const currentUser = await getCurrentUser();
      setUser(currentUser);
    } catch (err) {
      const message =
        err instanceof Error ? err.message : "Google-Login fehlgeschlagen";
      setError(message);
      throw err;
    }
  }, []);

  // Kein setUser(null) hier: logoutService() macht sofort einen harten
  // window.location.href-Reload zu /logout, der den gesamten React-Baum
  // (inkl. dieses States) ohnehin neu aufbaut. Ein lokales setUser(null)
  // würde stattdessen nur einen Render auf der AKTUELLEN Seite auslösen,
  // bevor die Navigation greift - isAuthenticated kippt kurz auf false,
  // ProtectedRoute zeigt dadurch kurz seinen eigenen Spinner, bevor /logout
  // überhaupt geladen ist: sichtbar als zwei verschiedene Spinner
  // hintereinander statt nur dem von /logout.
  const logout = useCallback(() => {
    logoutService();
  }, []);

  const updateUser = useCallback((updated: UserResponse) => {
    setUser(updated);
  }, []);

  const value: AuthContextValue = {
    user,
    isAuthenticated: !!user,
    isLoading,
    error,
    completeOAuthLogin,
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
